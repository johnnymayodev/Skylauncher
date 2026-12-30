//! Which games use the Skylauncher portal.
//!
//! Dolphin only shows a game the USB devices on a list in its settings. Settings can be
//! given for one game, in files that Dolphin reads each time that game starts. Putting
//! the portal there means it works however Dolphin was opened, even if it's open already.

// The rules are the same everywhere, but the portal only works on Windows so far.
#![cfg_attr(not(windows), allow(dead_code))]

use std::{
    collections::BTreeSet,
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
};

use serde::Serialize;

use crate::lock;

/// The Skylanders games for Wii. The codes start the game's ID in every region.
const GAMES: [(&str, &str); 5] = [
    ("SSP", "Spyro's Adventure"),
    ("SKY", "Giants"),
    ("SVX", "Swap Force"),
    ("SK8", "Trap Team"),
    ("SKN", "SuperChargers Racing"),
];

/// The portal's USB vendor and product, as Dolphin writes them.
const PORTAL: &str = "1430:0150";

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalGame {
    id: &'static str,
    name: &'static str,
    uses_portal: bool,
}

/// A section and a key in it.
type Setting = (&'static str, &'static str);

/// What the settings are called in one kind of file.
struct Names {
    devices: Setting,
    emulated: Setting,
}

/// In `Dolphin.ini`, for every game.
const GLOBAL: Names = Names {
    devices: ("USBPassthrough", "Devices"),
    emulated: ("EmulatedUSBDevices", "EmulateSkylanderPortal"),
};

/// In a game's own file.
const GAME: Names = Names {
    devices: ("Dolphin.USBPassthrough", "Devices"),
    emulated: ("Dolphin.EmulatedUSBDevices", "EmulateSkylanderPortal"),
};

type Devices = BTreeSet<String>;

/// The settings that decide which portal a game sees. `None` is for one a file leaves out.
#[derive(Clone, Debug, Default)]
struct PortalSettings {
    devices: Option<Devices>,
    /// Dolphin's own emulated portal. A game would use that one instead.
    emulated: Option<bool>,
}

impl PortalSettings {
    fn read(ini: &Ini, names: &Names) -> Self {
        Self {
            devices: ini.get(names.devices).map(|list| {
                list.split(',')
                    .map(|device| device.trim().to_lowercase())
                    .filter(|device| !device.is_empty())
                    .collect()
            }),
            emulated: ini
                .get(names.emulated)
                .map(|value| value.eq_ignore_ascii_case("true") || value == "1"),
        }
    }

    fn over(self, base: &Self) -> Self {
        Self {
            devices: self.devices.or_else(|| base.devices.clone()),
            emulated: self.emulated.or(base.emulated),
        }
    }

    fn lists_portal(&self) -> bool {
        self.devices
            .as_ref()
            .is_some_and(|list| list.contains(PORTAL))
    }

    fn uses_portal(&self) -> bool {
        self.lists_portal() && self.emulated != Some(true)
    }
}

/// The games' settings in Dolphin's user folder.
pub struct GameSettings {
    folder: PathBuf,
    global: PortalSettings,
}

impl GameSettings {
    pub fn open(user_folder: &Path) -> Result<Self, String> {
        let global = Ini::load(&user_folder.join("Config").join("Dolphin.ini"))?;
        Ok(Self {
            folder: user_folder.join("GameSettings"),
            global: PortalSettings::read(&global, &GLOBAL),
        })
    }

    pub fn games(&self) -> Result<Vec<PortalGame>, String> {
        GAMES
            .into_iter()
            .map(|(id, name)| {
                Ok(PortalGame {
                    id,
                    name,
                    uses_portal: self.uses_portal(id)?,
                })
            })
            .collect()
    }

    /// Adds the portal to a game, or removes it.
    pub fn set(&self, id: &str, use_portal: bool) -> Result<(), String> {
        // Changes happen one at a time so that none gets lost.
        static CHANGING: Mutex<()> = Mutex::new(());
        let _changing = lock(&CHANGING);
        let (id, _) = GAMES
            .into_iter()
            .find(|(known, _)| *known == id)
            .ok_or("Skylauncher doesn't know that game.")?;
        if use_portal {
            self.add(id)
        } else {
            self.remove(id)
        }
    }

    fn uses_portal(&self, id: &str) -> Result<bool, String> {
        let shared = Ini::load(&self.shared_file(id))?;
        let shared = PortalSettings::read(&shared, &GAME).over(&self.global);
        if !shared.uses_portal() {
            return Ok(false);
        }
        for path in self.narrower_files(id)? {
            let own = PortalSettings::read(&Ini::load(&path)?, &GAME);
            if !own.over(&shared).uses_portal() {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn add(&self, id: &str) -> Result<(), String> {
        // These win over the shared file, but only matter if they have a say in this.
        for path in self.narrower_files(id)? {
            let mut ini = Ini::load(&path)?;
            let own = PortalSettings::read(&ini, &GAME);
            if let Some(devices) = own.devices {
                ini.set(GAME.devices, &with_portal(devices));
            }
            if own.emulated.is_some() {
                ini.set(GAME.emulated, "False");
            }
            ini.save(&path)?;
        }
        let path = self.shared_file(id);
        let mut ini = Ini::load(&path)?;
        // A game's own list replaces the one for every game, so it needs those devices too.
        let current = PortalSettings::read(&ini, &GAME).over(&self.global);
        ini.set(
            GAME.devices,
            &with_portal(current.devices.unwrap_or_default()),
        );
        ini.set(GAME.emulated, "False");
        ini.save(&path)
    }

    fn remove(&self, id: &str) -> Result<(), String> {
        let mut others = self.global.devices.clone().unwrap_or_default();
        others.remove(PORTAL);

        let was_used = self.uses_portal(id)?;
        let shared = self.shared_file(id);
        for path in self.narrower_files(id)?.into_iter().chain([shared.clone()]) {
            let mut ini = Ini::load(&path)?;
            let own = PortalSettings::read(&ini, &GAME);
            if own.lists_portal() {
                let mut left = own.devices.clone().unwrap_or_default();
                left.remove(PORTAL);
                // Without a list of its own, the game goes back to the one for every game.
                if left.is_empty() || left == others {
                    ini.remove(GAME.devices);
                } else {
                    ini.set(GAME.devices, &join(&left));
                }
            }
            if own.emulated == Some(false) && (own.lists_portal() || was_used) {
                ini.remove(GAME.emulated);
            }
            // The user put the portal on the list for every game, so this one needs its own.
            if path == shared && self.global.lists_portal() && ini.get(GAME.devices).is_none() {
                ini.set(GAME.devices, &join(&others));
            }
            ini.save(&path)?;
        }
        Ok(())
    }

    /// The file for every region and version of a game.
    fn shared_file(&self, id: &str) -> PathBuf {
        self.folder.join(format!("{id}.ini"))
    }

    /// Files for one region, such as `SSPE52.ini`, or one version, such as `SSPE52r1.ini`.
    fn narrower_files(&self, id: &str) -> Result<Vec<PathBuf>, String> {
        let entries = match fs::read_dir(&self.folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(cant_read(&self.folder, &error)),
        };
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| is_narrower_file(path, id))
            .collect();
        files.sort_unstable();
        Ok(files)
    }
}

fn is_narrower_file(path: &Path, id: &str) -> bool {
    let is_ini = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("ini"));
    let name = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_uppercase();
    let Some((game, version)) = name.split_at_checked(6) else {
        return false;
    };
    let is_version = version.is_empty()
        || version.strip_prefix('R').is_some_and(|number| {
            !number.is_empty() && number.bytes().all(|digit| digit.is_ascii_digit())
        });
    is_ini && game.starts_with(id) && is_version
}

fn with_portal(mut devices: Devices) -> String {
    devices.insert(PORTAL.into());
    join(&devices)
}

fn join(devices: &Devices) -> String {
    devices
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(",")
}

fn cant_read(path: &Path, error: &io::Error) -> String {
    format!(
        "Dolphin's settings in {} couldn't be read: {error}",
        path.display()
    )
}

/// One of Dolphin's settings files. Everything Skylauncher doesn't change stays exactly
/// as it was: users write these files by hand too, with comments and cheat codes.
#[derive(Default)]
struct Ini {
    original: Vec<u8>,
    /// Each with its line ending. Bytes, because old files aren't always UTF-8.
    lines: Vec<Vec<u8>>,
}

enum Line {
    Section(String),
    Value { key: String, value: String },
    Other,
}

impl Ini {
    /// A missing file is the same as an empty one.
    fn load(path: &Path) -> Result<Self, String> {
        match fs::read(path) {
            Ok(bytes) => Ok(Self::parse(bytes)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(cant_read(path, &error)),
        }
    }

    fn parse(original: Vec<u8>) -> Self {
        let lines = original
            .split_inclusive(|&byte| byte == b'\n')
            .map(<[u8]>::to_vec)
            .collect();
        Self { original, lines }
    }

    fn save(&self, path: &Path) -> Result<(), String> {
        let bytes = self.lines.concat();
        if bytes == self.original {
            return Ok(());
        }
        let write = || {
            if bytes.trim_ascii().is_empty() {
                return fs::remove_file(path);
            }
            if let Some(folder) = path.parent() {
                fs::create_dir_all(folder)?;
            }
            // Write beside the real file and swap it in, so a crash can't leave half a file.
            let temporary = path.with_extension("ini.skylauncher-tmp");
            fs::write(&temporary, &bytes)?;
            fs::rename(&temporary, path).inspect_err(|_| {
                let _ = fs::remove_file(&temporary);
            })
        };
        write().map_err(|error| {
            format!(
                "Dolphin's settings in {} couldn't be changed: {error}",
                path.display()
            )
        })
    }

    /// Reads a line the way Dolphin does.
    fn read(line: &[u8]) -> Line {
        let text = String::from_utf8_lossy(line);
        let text = text.trim_start_matches('\u{feff}').trim_end();
        if let Some(section) = text.strip_prefix('[') {
            return match section.split_once(']') {
                Some((name, _)) => Line::Section(name.into()),
                None => Line::Other,
            };
        }
        // Comments, and the names and lines of patches and cheat codes.
        if text.starts_with(['#', '$', '+', '*']) {
            return Line::Other;
        }
        match text.split_once('=') {
            Some((key, value)) => {
                let value = value.trim();
                let unquoted = value
                    .strip_prefix('"')
                    .and_then(|value| value.strip_suffix('"'));
                Line::Value {
                    key: key.trim().into(),
                    value: unquoted.unwrap_or(value).into(),
                }
            }
            None => Line::Other,
        }
    }

    /// The lines with this setting, and its value on each. Dolphin uses the last one.
    fn find(&self, (section, key): Setting) -> Vec<(usize, String)> {
        let mut inside = false;
        let mut found = Vec::new();
        for (at, line) in self.lines.iter().enumerate() {
            match Self::read(line) {
                Line::Section(name) => inside = name.eq_ignore_ascii_case(section),
                Line::Value { key: name, value } if inside && name.eq_ignore_ascii_case(key) => {
                    found.push((at, value));
                }
                _ => {}
            }
        }
        found
    }

    fn get(&self, setting: Setting) -> Option<String> {
        self.find(setting).pop().map(|(_, value)| value)
    }

    fn set(&mut self, setting: Setting, value: &str) {
        let (section, key) = setting;
        // What Dolphin itself writes on Windows, unless the file does it differently.
        let ending = match self.lines.first() {
            Some(line) if line.ends_with(b"\n") && !line.ends_with(b"\r\n") => "\n",
            _ => "\r\n",
        };
        let line = format!("{key} = {value}{ending}").into_bytes();
        if let Some((at, current)) = self.find(setting).pop() {
            if current != value {
                self.lines[at] = line;
            }
            return;
        }
        if let Some(last) = self.lines.last_mut()
            && !last.ends_with(b"\n")
        {
            last.extend_from_slice(ending.as_bytes());
        }
        let header = self.lines.iter().position(
            |line| matches!(Self::read(line), Line::Section(name) if name.eq_ignore_ascii_case(section)),
        );
        match header {
            Some(header) => self.lines.insert(header + 1, line),
            None => {
                let header = format!("[{section}]{ending}").into_bytes();
                self.lines.extend([header, line]);
            }
        }
    }

    /// Also removes the section if nothing else is in it.
    fn remove(&mut self, setting: Setting) {
        for (at, _) in self.find(setting).into_iter().rev() {
            self.lines.remove(at);
            let is_header = |line: &Vec<u8>| matches!(Self::read(line), Line::Section(_));
            let is_last = self.lines.get(at).is_none_or(is_header);
            if is_last && at > 0 && is_header(&self.lines[at - 1]) {
                self.lines.remove(at - 1);
            }
        }
    }
}

/// What decides where Dolphin keeps its settings on Windows.
#[derive(Default)]
struct UserFolders {
    /// Whether the registry says to keep them beside `Dolphin.exe`.
    beside_program: bool,
    /// The folder named in the registry.
    registered: Option<PathBuf>,
    documents: Option<PathBuf>,
    app_data: Option<PathBuf>,
}

impl UserFolders {
    /// The same rules, in the same order, as `SetUserDirectory` in Dolphin's source.
    fn pick(self, dolphin: &Path) -> PathBuf {
        let program_folder = dolphin.parent().unwrap_or(Path::new(""));
        if self.beside_program || program_folder.join("portable.txt").exists() {
            return program_folder.join("User");
        }
        self.registered
            .or_else(|| {
                let old = self.documents?.join("Dolphin Emulator");
                old.exists().then_some(old)
            })
            .or_else(|| Some(self.app_data?.join("Dolphin Emulator")))
            .unwrap_or_else(|| program_folder.join("User"))
    }
}

/// Where this copy of Dolphin keeps its settings.
#[cfg(windows)]
pub fn user_folder(
    dolphin: &Path,
    documents: Option<PathBuf>,
    app_data: Option<PathBuf>,
) -> Result<PathBuf, String> {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};

    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Dolphin Emulator");
    let folders = UserFolders {
        beside_program: key
            .as_ref()
            .is_ok_and(|key| key.get_value("LocalUserConfig").unwrap_or(0u32) != 0),
        registered: key
            .and_then(|key| key.get_value::<String, _>("UserConfigPath"))
            .ok()
            .filter(|path| !path.is_empty())
            .map(PathBuf::from),
        documents,
        app_data,
    };
    Ok(folders.pick(dolphin))
}

#[cfg(not(windows))]
pub fn user_folder(
    _dolphin: &Path,
    _documents: Option<PathBuf>,
    _app_data: Option<PathBuf>,
) -> Result<PathBuf, String> {
    Err("The Skylauncher portal only works on Windows for now.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    const ADDED: &str = "[Dolphin.USBPassthrough]\r\nDevices = 1430:0150\r\n\
                         [Dolphin.EmulatedUSBDevices]\r\nEmulateSkylanderPortal = False\r\n";

    struct Dolphin(TempDir);

    impl Dolphin {
        fn new(global: &str) -> Self {
            let dir = TempDir::new();
            for folder in ["Config", "GameSettings"] {
                fs::create_dir(dir.path().join(folder)).unwrap();
            }
            fs::write(dir.path().join("Config/Dolphin.ini"), global).unwrap();
            Self(dir)
        }

        fn file(&self, name: &str) -> PathBuf {
            self.0.path().join("GameSettings").join(name)
        }

        fn write(&self, name: &str, text: &str) {
            fs::write(self.file(name), text).unwrap();
        }

        fn read(&self, name: &str) -> String {
            fs::read_to_string(self.file(name)).unwrap()
        }

        fn set(&self, id: &str, use_portal: bool) {
            let settings = GameSettings::open(self.0.path()).unwrap();
            settings.set(id, use_portal).unwrap();
            assert_eq!(self.uses_portal(id), use_portal);
        }

        fn uses_portal(&self, id: &str) -> bool {
            let games = GameSettings::open(self.0.path()).unwrap().games().unwrap();
            games.iter().find(|game| game.id == id).unwrap().uses_portal
        }
    }

    #[test]
    fn adding_and_removing_leaves_nothing_behind() {
        let dolphin = Dolphin::new("");
        dolphin.set("SSP", true);
        assert_eq!(dolphin.read("SSP.ini"), ADDED);
        assert!(!dolphin.uses_portal("SKY"));
        dolphin.set("SSP", true);
        assert_eq!(dolphin.read("SSP.ini"), ADDED);
        dolphin.set("SSP", false);
        assert_eq!(
            fs::read_dir(dolphin.0.path().join("GameSettings"))
                .unwrap()
                .count(),
            0
        );
    }

    #[test]
    fn works_before_dolphin_has_been_opened() {
        let dir = TempDir::new();
        let settings = GameSettings::open(&dir.path().join("Dolphin Emulator")).unwrap();
        assert!(settings.games().unwrap().iter().all(|it| !it.uses_portal));
        settings.set("SVX", false).unwrap();
        settings.set("SVX", true).unwrap();
        assert!(settings.uses_portal("SVX").unwrap());
        assert!(settings.set("../SVX", true).is_err());
    }

    #[test]
    fn everything_else_in_the_file_stays() {
        let dolphin = Dolphin::new("");
        let own = "\u{feff}# Mine\n[Video_Hacks]\nEFBScale = 2\n\n[Gecko]\n$Code = 1\nDevices = no";
        dolphin.write("SSP.ini", own);
        dolphin.set("SSP", true);
        assert_eq!(
            dolphin.read("SSP.ini"),
            format!("{own}\n{}", ADDED.replace("\r\n", "\n"))
        );
        dolphin.set("SSP", false);
        assert_eq!(dolphin.read("SSP.ini"), format!("{own}\n"));
    }

    #[test]
    fn text_that_is_not_utf8_stays() {
        let dolphin = Dolphin::new("");
        let own = b"[Core]\r\n# \x83\x58\x83\x4a\r\nCPUThread = True\r\n";
        fs::write(dolphin.file("SSP.ini"), own).unwrap();
        dolphin.set("SSP", true);
        dolphin.set("SSP", false);
        assert_eq!(fs::read(dolphin.file("SSP.ini")).unwrap(), own);
    }

    #[test]
    fn other_usb_devices_still_reach_the_game() {
        let dolphin = Dolphin::new("[USBPassthrough]\nDevices = 057e:0308,046D:0A03\n");
        dolphin.set("SSP", true);
        assert!(
            dolphin
                .read("SSP.ini")
                .contains("Devices = 046d:0a03,057e:0308,1430:0150")
        );
        dolphin.set("SSP", false);
        assert!(!dolphin.file("SSP.ini").exists());

        dolphin.write(
            "SSP.ini",
            "[Dolphin.USBPassthrough]\r\nDevices = 1234:5678\r\n",
        );
        dolphin.set("SSP", true);
        assert!(
            dolphin
                .read("SSP.ini")
                .contains("Devices = 1234:5678,1430:0150")
        );
        dolphin.set("SSP", false);
        assert_eq!(
            dolphin.read("SSP.ini"),
            "[Dolphin.USBPassthrough]\r\nDevices = 1234:5678\r\n"
        );
    }

    #[test]
    fn an_emulated_portal_gives_way_until_the_portal_is_removed() {
        let dolphin = Dolphin::new(
            "[EmulatedUSBDevices]\nEmulateSkylanderPortal = True\n\
             [USBPassthrough]\nDevices = 1430:0150\n",
        );
        // The game would see the emulated one, even though the other is on the list.
        assert!(!dolphin.uses_portal("SSP"));
        dolphin.set("SSP", true);
        dolphin.set("SSP", false);
        assert!(!dolphin.read("SSP.ini").contains("EmulateSkylanderPortal"));
    }

    #[test]
    fn a_portal_listed_for_every_game_can_be_removed_from_one() {
        let dolphin = Dolphin::new("[USBPassthrough]\nDevices = 1430:0150,057e:0308\n");
        assert!(dolphin.uses_portal("SSP"));
        dolphin.set("SSP", false);
        assert_eq!(
            dolphin.read("SSP.ini"),
            "[Dolphin.USBPassthrough]\r\nDevices = 057e:0308\r\n"
        );
        assert!(dolphin.uses_portal("SKY"));
        dolphin.set("SSP", true);
    }

    #[test]
    fn files_for_one_region_or_version_are_kept_in_step() {
        let dolphin = Dolphin::new("");
        let unrelated = "[Core]\nCPUThread = False\n";
        dolphin.write("SSPP52.ini", unrelated);
        dolphin.write(
            "SSPE52.ini",
            "[dolphin.emulatedusbdevices]\nemulateskylanderportal = True\n",
        );
        // Dolphin copies the shared settings here when the user changes the game's own.
        dolphin.write("SSPE52r1.ini", ADDED);
        dolphin.write("SSPE52-backup.ini", ADDED);
        dolphin.set("SSP", true);
        assert_eq!(dolphin.read("SSPP52.ini"), unrelated);
        dolphin.set("SSP", false);
        assert!(!dolphin.file("SSPE52r1.ini").exists());
        assert_eq!(dolphin.read("SSPE52-backup.ini"), ADDED);
    }

    #[test]
    fn settings_that_cannot_be_read_are_not_replaced() {
        let dolphin = Dolphin::new("");
        fs::create_dir(dolphin.file("SSP.ini")).unwrap();
        let settings = GameSettings::open(dolphin.0.path()).unwrap();
        assert!(settings.games().is_err());
        assert!(settings.set("SSP", true).is_err());
        assert!(dolphin.file("SSP.ini").is_dir());
    }

    #[test]
    fn finds_the_user_folder_like_dolphin_does() {
        let dir = TempDir::new();
        let program = dir.path().join("Dolphin-x64");
        let documents = dir.path().join("Documents");
        fs::create_dir_all(&program).unwrap();
        let exe = program.join("Dolphin.exe");
        let folders = |beside_program, registered: Option<&str>| UserFolders {
            beside_program,
            registered: registered.map(PathBuf::from),
            documents: Some(documents.clone()),
            app_data: Some("AppData".into()),
        };

        assert_eq!(UserFolders::default().pick(&exe), program.join("User"));
        assert_eq!(
            folders(false, None).pick(&exe),
            Path::new("AppData").join("Dolphin Emulator")
        );
        let old = documents.join("Dolphin Emulator");
        fs::create_dir_all(&old).unwrap();
        assert_eq!(folders(false, None).pick(&exe), old);
        assert_eq!(folders(false, Some("D:/")).pick(&exe), Path::new("D:/"));
        assert_eq!(folders(true, Some("D:/")).pick(&exe), program.join("User"));
        fs::write(program.join("portable.txt"), "").unwrap();
        assert_eq!(folders(false, Some("D:/")).pick(&exe), program.join("User"));
    }
}
