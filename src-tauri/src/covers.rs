//! Pictures that the user chose as covers for games, instead of the ones in the app.

use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
};

use base64::{Engine, engine::general_purpose::STANDARD};

use crate::{
    games::{GAMES, known_game},
    lock,
};

/// Far more than any cover needs. The whole picture is held in memory.
const MAX_SIZE: u64 = 20 * 1024 * 1024;

/// What the frontend can show, and what users can choose.
pub const EXTENSIONS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

/// The folder with copies of the user's pictures.
pub struct OwnCovers(pub PathBuf);

impl OwnCovers {
    /// The pictures as `data:` URLs, by game ID. A game keeps its usual cover if the user's
    /// can't be read.
    pub fn all(&self) -> HashMap<&'static str, String> {
        GAMES
            .into_iter()
            .filter_map(|(id, _)| {
                let bytes = read(&self.0.join(id)).ok()?;
                Some((id, picture(&bytes).ok()?))
            })
            .collect()
    }

    /// Copies the user's picture, so that it doesn't matter what happens to the original.
    pub fn choose(&self, id: &str, path: &Path) -> Result<String, String> {
        let id = known_game(id)?;
        let bytes = read(path)?;
        let picture = picture(&bytes)?;
        save(&self.0.join(id), &bytes)
            .map_err(|error| format!("The cover couldn't be saved: {error}"))?;
        Ok(picture)
    }

    /// Goes back to the cover in the app.
    pub fn reset(&self, id: &str) -> Result<(), String> {
        match fs::remove_file(self.0.join(known_game(id)?)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                Err(format!("Your cover couldn't be removed: {error}"))
            }
            _ => Ok(()),
        }
    }
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    let unreadable = |error| format!("That picture can't be opened: {error}");
    if fs::metadata(path).map_err(unreadable)?.len() > MAX_SIZE {
        return Err("That picture is too big. Choose one under 20 MB.".into());
    }
    fs::read(path).map_err(unreadable)
}

/// As a `data:` URL.
fn picture(bytes: &[u8]) -> Result<String, String> {
    let kind = match bytes {
        [0x89, b'P', b'N', b'G', ..] => "png",
        [0xFF, 0xD8, 0xFF, ..] => "jpeg",
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => "webp",
        _ => {
            return Err(
                "That's not a picture Skylauncher can use. Choose a PNG, JPEG or WebP.".into(),
            );
        }
    };
    Ok(format!(
        "data:image/{kind};base64,{}",
        STANDARD.encode(bytes)
    ))
}

fn save(path: &Path, bytes: &[u8]) -> io::Result<()> {
    // One at a time, because they'd use the same temporary file.
    static SAVING: Mutex<()> = Mutex::new(());
    let _saving = lock(&SAVING);
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    // Write beside the real file and swap it in, so a crash can't leave half a picture.
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, bytes)?;
    fs::rename(temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
    const PNG_URL: &str = "data:image/png;base64,iVBORw0KGgo=";

    fn covers(dir: &TempDir) -> OwnCovers {
        OwnCovers(dir.path().join("config/covers"))
    }

    #[test]
    fn a_chosen_picture_is_kept_until_it_is_reset() {
        let dir = TempDir::new();
        let covers = covers(&dir);
        assert!(covers.all().is_empty());
        let path = dir.path().join("mine.png");
        fs::write(&path, PNG).unwrap();
        assert_eq!(covers.choose("SSP", &path), Ok(PNG_URL.into()));

        fs::remove_file(&path).unwrap();
        assert_eq!(covers.all(), HashMap::from([("SSP", PNG_URL.into())]));
        covers.reset("SSP").unwrap();
        covers.reset("SSP").unwrap();
        assert!(covers.all().is_empty());
    }

    #[test]
    fn the_kind_of_picture_comes_from_its_contents() {
        for (bytes, kind) in [
            (PNG, "png"),
            (b"\xFF\xD8\xFF\xE0", "jpeg"),
            (b"RIFF\0\0\0\0WEBP", "webp"),
        ] {
            let url = picture(bytes).unwrap();
            assert!(url.starts_with(&format!("data:image/{kind};base64,")));
        }
    }

    #[test]
    fn a_file_that_cannot_be_used_leaves_the_cover_alone() {
        let dir = TempDir::new();
        let covers = covers(&dir);
        let path = dir.path().join("picture.png");
        fs::write(&path, PNG).unwrap();
        covers.choose("SSP", &path).unwrap();

        fs::write(&path, "text").unwrap();
        assert!(covers.choose("SSP", &path).is_err());
        assert!(covers.choose("SSP", &dir.path().join("gone.png")).is_err());
        let huge = fs::File::create(&path).unwrap();
        huge.set_len(MAX_SIZE + 1).unwrap();
        assert!(covers.choose("SSP", &path).is_err());
        assert_eq!(covers.all(), HashMap::from([("SSP", PNG_URL.into())]));
    }

    #[test]
    fn a_damaged_copy_is_ignored() {
        let dir = TempDir::new();
        let covers = covers(&dir);
        fs::create_dir_all(&covers.0).unwrap();
        fs::write(covers.0.join("SSP"), "text").unwrap();
        assert!(covers.all().is_empty());
    }

    #[test]
    fn only_known_games_have_covers() {
        let dir = TempDir::new();
        let covers = covers(&dir);
        let path = dir.path().join("mine.png");
        fs::write(&path, PNG).unwrap();
        assert!(covers.choose("../SSP", &path).is_err());
        assert!(covers.reset("../SSP").is_err());
    }
}
