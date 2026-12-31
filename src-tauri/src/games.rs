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

use crate::{
    ini::{Ini, Setting, cant_read},
    lock,
    user_folder::UserFolder,
};

/// The Skylanders games for Wii. The codes start the game's ID in every region.
pub const GAMES: [(&str, &str); 5] = [
    ("SSP", "Spyro's Adventure"),
    ("SKY", "Giants"),
    ("SVX", "Swap Force"),
    ("SK8", "Trap Team"),
    ("SKN", "SuperChargers Racing"),
];

/// Checks an ID that came from the frontend, returning its canonical ID and name.
pub fn game(id: &str) -> Result<(&'static str, &'static str), String> {
    GAMES
        .into_iter()
        .find(|(known, _)| *known == id)
        .ok_or_else(|| "Skylauncher doesn't know that game.".into())
}

/// Checks an ID that came from the frontend.
pub fn known_game(id: &str) -> Result<&'static str, String> {
    game(id).map(|(id, _)| id)
}

/// The portal's USB vendor and product, as Dolphin writes them.
const PORTAL: &str = "1430:0150";

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalGame {
    id: &'static str,
    name: &'static str,
    uses_portal: bool,
}

/// What the settings are called in one kind of file.
struct Names {
    devices: Setting<'static>,
    emulated: Setting<'static>,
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
    pub fn open(user_folder: UserFolder) -> Result<Self, String> {
        let global = Ini::load(&user_folder.dolphin_ini())?;
        Ok(Self {
            folder: user_folder.game_settings,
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
        let id = known_game(id)?;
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
            let settings = GameSettings::open(UserFolder::at(self.0.path())).unwrap();
            settings.set(id, use_portal).unwrap();
            assert_eq!(self.uses_portal(id), use_portal);
        }

        fn uses_portal(&self, id: &str) -> bool {
            let games = GameSettings::open(UserFolder::at(self.0.path()))
                .unwrap()
                .games()
                .unwrap();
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
        let settings =
            GameSettings::open(UserFolder::at(&dir.path().join("Dolphin Emulator"))).unwrap();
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
        let settings = GameSettings::open(UserFolder::at(dolphin.0.path())).unwrap();
        assert!(settings.games().is_err());
        assert!(settings.set("SSP", true).is_err());
        assert!(dolphin.file("SSP.ini").is_dir());
    }
}
