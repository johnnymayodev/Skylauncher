//! User settings, stored as JSON in the app's config folder.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
};

use serde::{Deserialize, Serialize};

use crate::{driver::PendingRestart, lock};

const FILE_NAME: &str = "settings.json";

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub dolphin_path: Option<PathBuf>,
    pub figures_folder: Option<PathBuf>,
    /// Whether the user has unplugged the portal. It's plugged in otherwise.
    pub portal_unplugged: bool,
    /// Whether Play only starts the game. It gets the portal ready for it otherwise.
    pub play_without_portal: bool,
    pub driver_restart: Option<PendingRestart>,
    /// The driver that Skylauncher installed, as `Installed::recorded_at`. Any other copy
    /// belongs to someone else.
    pub own_driver: Option<u64>,
}

impl Settings {
    /// A missing or unreadable file means starting over with defaults, so a damaged
    /// file sends the user back through setup instead of blocking the app.
    pub fn load(config_dir: &Path) -> Self {
        fs::read(config_dir.join(FILE_NAME))
            .ok()
            .and_then(|json| serde_json::from_slice(&json).ok())
            .unwrap_or_default()
    }

    /// Changes the saved settings, one change at a time so that none gets lost.
    pub fn update(config_dir: &Path, change: impl FnOnce(&mut Self)) -> Result<(), String> {
        static UPDATING: Mutex<()> = Mutex::new(());
        let _updating = lock(&UPDATING);
        let mut settings = Self::load(config_dir);
        change(&mut settings);
        settings
            .save(config_dir)
            .map_err(|error| format!("Your settings couldn't be saved: {error}"))
    }

    fn save(&self, config_dir: &Path) -> io::Result<()> {
        fs::create_dir_all(config_dir)?;
        // Write beside the real file and swap it in, so a crash can't leave half a file.
        let temporary = config_dir.join("settings.json.tmp");
        fs::write(&temporary, serde_json::to_vec_pretty(self)?)?;
        fs::rename(temporary, config_dir.join(FILE_NAME))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    #[test]
    fn saved_settings_load_again() {
        let dir = TempDir::new();
        let config = dir.path().join("not-created-yet");
        for path in ["first", "second"] {
            let settings = Settings {
                dolphin_path: Some(path.into()),
                ..Settings::default()
            };
            settings.save(&config).unwrap();
            assert_eq!(Settings::load(&config), settings);
        }
    }

    #[test]
    fn an_update_keeps_the_other_settings() {
        let dir = TempDir::new();
        // Written by a version that only knew about Dolphin.
        fs::write(dir.path().join(FILE_NAME), r#"{ "dolphinPath": "here" }"#).unwrap();
        Settings::update(dir.path(), |s| s.figures_folder = Some("figures".into())).unwrap();
        Settings::update(dir.path(), |s| s.portal_unplugged = true).unwrap();
        Settings::update(dir.path(), |s| s.play_without_portal = true).unwrap();
        assert_eq!(
            Settings::load(dir.path()),
            Settings {
                dolphin_path: Some("here".into()),
                figures_folder: Some("figures".into()),
                portal_unplugged: true,
                play_without_portal: true,
                driver_restart: None,
                own_driver: None,
            }
        );
    }

    #[test]
    fn missing_or_damaged_settings_fall_back_to_defaults() {
        let dir = TempDir::new();
        assert_eq!(Settings::load(dir.path()), Settings::default());
        fs::write(dir.path().join(FILE_NAME), "{ not json").unwrap();
        assert_eq!(Settings::load(dir.path()), Settings::default());
    }
}
