//! User settings, stored as JSON in the app's config folder.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

const FILE_NAME: &str = "settings.json";

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub dolphin_path: Option<PathBuf>,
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

    pub fn save(&self, config_dir: &Path) -> io::Result<()> {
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
            };
            settings.save(&config).unwrap();
            assert_eq!(Settings::load(&config), settings);
        }
    }

    #[test]
    fn missing_or_damaged_settings_fall_back_to_defaults() {
        let dir = TempDir::new();
        assert_eq!(Settings::load(dir.path()), Settings::default());
        fs::write(dir.path().join(FILE_NAME), "{ not json").unwrap();
        assert_eq!(Settings::load(dir.path()), Settings::default());
    }
}
