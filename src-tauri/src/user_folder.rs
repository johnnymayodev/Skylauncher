//! Where a copy of Dolphin keeps its settings.

use std::path::{Path, PathBuf};

use crate::dolphin::{FLATPAK_ID, Platform};

/// The parts of Dolphin's user folder that Skylauncher uses. They're all in one folder,
/// except on Linux, where Dolphin usually follows the desktop's rules.
#[derive(Debug, PartialEq, Eq)]
pub struct UserFolder {
    /// Has the settings for every game, in `Dolphin.ini`.
    pub config: PathBuf,
    /// Has files with settings for one game.
    pub game_settings: PathBuf,
}

impl UserFolder {
    pub fn at(folder: &Path) -> Self {
        Self {
            config: folder.join("Config"),
            game_settings: folder.join("GameSettings"),
        }
    }

    pub fn dolphin_ini(&self) -> PathBuf {
        self.config.join("Dolphin.ini")
    }
}

/// What decides where Dolphin keeps its settings.
#[derive(Default)]
pub struct Places {
    pub home: Option<PathBuf>,
    pub documents: Option<PathBuf>,
    /// Where programs keep their settings: the roaming folder on Windows, Application
    /// Support on macOS, and `~/.config` on Linux.
    pub config: Option<PathBuf>,
    /// The same as `config`, except on Linux, where it's `~/.local/share`.
    pub data: Option<PathBuf>,
    /// The folder named in the registry, or on other systems in an environment variable.
    pub named: Option<PathBuf>,
    /// Whether the registry says to keep them beside `Dolphin.exe`.
    pub beside_program: bool,
}

impl Places {
    /// Adds what the user or Dolphin itself has set on this computer.
    pub fn with_overrides(mut self) -> Self {
        #[cfg(windows)]
        {
            use winreg::{RegKey, enums::HKEY_CURRENT_USER};

            let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Dolphin Emulator");
            self.beside_program = key
                .as_ref()
                .is_ok_and(|key| key.get_value("LocalUserConfig").unwrap_or(0u32) != 0);
            self.named = key
                .and_then(|key| key.get_value::<String, _>("UserConfigPath"))
                .ok()
                .filter(|path| !path.is_empty())
                .map(PathBuf::from);
        }
        #[cfg(not(windows))]
        {
            self.named = std::env::var_os("DOLPHIN_EMU_USERPATH").map(PathBuf::from);
        }
        self
    }

    /// The same rules, in the same order, as `SetUserDirectory` in Dolphin's source.
    pub fn user_folder(self, dolphin: &Path, platform: Platform) -> Result<UserFolder, String> {
        let program_folder = dolphin.parent().unwrap_or(Path::new(""));
        let portable = program_folder.join("User");
        let is_portable = self.beside_program || program_folder.join("portable.txt").exists();
        let folder = match platform {
            Platform::Windows if is_portable => Some(portable),
            Platform::Windows => self
                .named
                .or_else(|| {
                    let old = self.documents?.join("Dolphin Emulator");
                    old.exists().then_some(old)
                })
                .or_else(|| Some(self.config?.join("Dolphin Emulator")))
                .or(Some(portable)),
            Platform::MacOs => self.named.or_else(|| Some(self.config?.join("Dolphin"))),
            Platform::Linux if dolphin.file_name().is_some_and(|name| name == FLATPAK_ID) => {
                // Flatpak gives each app its own copy of the desktop's folders.
                return linux_folder(self.home.map(|home| {
                    let app = home.join(".var/app").join(FLATPAK_ID);
                    (app.join("config"), app.join("data"))
                }));
            }
            Platform::Linux if is_portable => Some(portable),
            Platform::Linux => {
                let old = self
                    .home
                    .map(|home| home.join(".dolphin-emu"))
                    .filter(|old| old.exists());
                match self.named.or(old) {
                    Some(folder) => Some(folder),
                    None => return linux_folder(self.config.zip(self.data)),
                }
            }
        };
        folder
            .map(|folder| UserFolder::at(&folder))
            .ok_or_else(cant_find)
    }
}

fn linux_folder(config_and_data: Option<(PathBuf, PathBuf)>) -> Result<UserFolder, String> {
    let (config, data) = config_and_data.ok_or_else(cant_find)?;
    Ok(UserFolder {
        config: config.join("dolphin-emu"),
        game_settings: data.join("dolphin-emu").join("GameSettings"),
    })
}

fn cant_find() -> String {
    "Dolphin's settings folder couldn't be found.".into()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::test_support::TempDir;

    #[test]
    fn finds_the_user_folder_like_dolphin_does_on_windows() {
        let dir = TempDir::new();
        let program = dir.path().join("Dolphin-x64");
        let documents = dir.path().join("Documents");
        fs::create_dir_all(&program).unwrap();
        let exe = program.join("Dolphin.exe");
        let find = |places: Places| places.user_folder(&exe, Platform::Windows).unwrap();
        let places = |beside_program, named: Option<&str>| Places {
            beside_program,
            named: named.map(PathBuf::from),
            documents: Some(documents.clone()),
            config: Some("AppData".into()),
            ..Places::default()
        };
        let portable = UserFolder::at(&program.join("User"));

        assert_eq!(find(Places::default()), portable);
        assert_eq!(
            find(places(false, None)),
            UserFolder::at(&Path::new("AppData").join("Dolphin Emulator"))
        );
        let old = documents.join("Dolphin Emulator");
        fs::create_dir_all(&old).unwrap();
        assert_eq!(find(places(false, None)), UserFolder::at(&old));
        let named = UserFolder::at(Path::new("D:/"));
        assert_eq!(find(places(false, Some("D:/"))), named);
        assert_eq!(find(places(true, Some("D:/"))), portable);
        fs::write(program.join("portable.txt"), "").unwrap();
        assert_eq!(find(places(false, Some("D:/"))), portable);
    }

    #[test]
    fn finds_the_user_folder_like_dolphin_does_on_macos() {
        let app = Path::new("/Applications/Dolphin.app");
        let places = |named: Option<&str>| Places {
            config: Some("Application Support".into()),
            named: named.map(PathBuf::from),
            ..Places::default()
        };
        assert_eq!(
            places(None).user_folder(app, Platform::MacOs).unwrap(),
            UserFolder::at(Path::new("Application Support/Dolphin"))
        );
        assert_eq!(
            places(Some("/mine"))
                .user_folder(app, Platform::MacOs)
                .unwrap(),
            UserFolder::at(Path::new("/mine"))
        );
        assert!(Places::default().user_folder(app, Platform::MacOs).is_err());
    }

    #[test]
    fn finds_the_user_folder_like_dolphin_does_on_linux() {
        let home = TempDir::new();
        let find = |program: &Path, named: Option<&str>| {
            Places {
                home: Some(home.path().into()),
                config: Some("config".into()),
                data: Some("data".into()),
                named: named.map(PathBuf::from),
                ..Places::default()
            }
            .user_folder(program, Platform::Linux)
            .unwrap()
        };
        let program = Path::new("/usr/bin/dolphin-emu");
        assert_eq!(
            find(program, None),
            UserFolder {
                config: Path::new("config").join("dolphin-emu"),
                game_settings: Path::new("data/dolphin-emu/GameSettings").into(),
            }
        );
        let old = home.path().join(".dolphin-emu");
        fs::create_dir(&old).unwrap();
        assert_eq!(find(program, None), UserFolder::at(&old));
        assert_eq!(
            find(program, Some("/mine")),
            UserFolder::at(Path::new("/mine"))
        );
        let flatpak = Path::new("/var/lib/flatpak/exports/bin").join(FLATPAK_ID);
        assert_eq!(
            find(&flatpak, None).config,
            home.path()
                .join(".var/app")
                .join(FLATPAK_ID)
                .join("config/dolphin-emu")
        );
    }
}
