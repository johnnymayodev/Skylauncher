//! Which Skylanders games the user has added to Dolphin.
//!
//! Dolphin lists what's in the game folders it has been given, so Skylauncher looks in the
//! same ones. Dolphin's own list, `gamelist.cache`, changes format between its versions.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::{disc, files, games::GAMES, ini::Ini};

const FOLDER_COUNT: (&str, &str) = ("General", "ISOPaths");
const SUBFOLDERS_TOO: (&str, &str) = ("General", "RecursiveISOPaths");

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct GameLibrary {
    /// Every Skylanders game for Wii, in the order they came out.
    games: Vec<LibraryGame>,
    /// Dolphin's game folders.
    folders: Vec<PathBuf>,
    /// Those that were moved, deleted, or are on a drive that's not connected.
    unavailable: Vec<PathBuf>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct LibraryGame {
    id: &'static str,
    name: &'static str,
    /// Whether it's in one of Dolphin's game folders.
    found: bool,
}

impl GameLibrary {
    /// `dolphin_folder` is where relative paths start.
    pub fn look(dolphin_ini: &Path, dolphin_folder: &Path) -> Result<Self, String> {
        let GameFiles {
            folders,
            unavailable,
            files,
        } = GameFiles::look(dolphin_ini, dolphin_folder)?;
        let discs: Vec<String> = files
            .iter()
            .filter_map(|path| disc::wii_game_id(path))
            .collect();
        let games = GAMES
            .into_iter()
            .map(|(id, name)| LibraryGame {
                id,
                name,
                found: discs.iter().any(|disc| disc.starts_with(id)),
            })
            .collect();
        Ok(Self {
            games,
            folders,
            unavailable,
        })
    }
}

/// The file of a game, by an ID from `GAMES`. `None` if Dolphin doesn't have it.
pub fn find_game(
    dolphin_ini: &Path,
    dolphin_folder: &Path,
    id: &str,
) -> Result<Option<PathBuf>, String> {
    let files = GameFiles::look(dolphin_ini, dolphin_folder)?.files;
    Ok(files
        .into_iter()
        .find(|path| disc::wii_game_id(path).is_some_and(|disc| disc.starts_with(id))))
}

/// Everything in Dolphin's game folders that could be a game.
struct GameFiles {
    folders: Vec<PathBuf>,
    unavailable: Vec<PathBuf>,
    files: Vec<PathBuf>,
}

impl GameFiles {
    fn look(dolphin_ini: &Path, dolphin_folder: &Path) -> Result<Self, String> {
        let settings = Ini::load(dolphin_ini)?;
        let depth = match settings.get(SUBFOLDERS_TOO) {
            Some(value) if value.eq_ignore_ascii_case("true") || value == "1" => usize::MAX,
            _ => 0,
        };
        let folders = game_folders(&settings, dolphin_folder);
        let mut files = Vec::new();
        let unavailable = folders
            .iter()
            .filter(|folder| files::find(folder, depth, &disc::EXTENSIONS, &mut files).is_err())
            .cloned()
            .collect();
        Ok(Self {
            folders,
            unavailable,
            files,
        })
    }
}

fn game_folders(settings: &Ini, dolphin_folder: &Path) -> Vec<PathBuf> {
    let count = settings
        .get(FOLDER_COUNT)
        .and_then(|count| count.parse::<usize>().ok())
        .unwrap_or(0);
    let mut folders = Vec::new();
    // Dolphin leaves the entries of removed folders empty, so a gap isn't the end. The
    // limit is for a damaged file.
    for at in 0..count.min(1000) {
        let Some(path) = settings
            .get(("General", &format!("ISOPath{at}")))
            .filter(|path| !path.is_empty())
        else {
            continue;
        };
        // Dolphin mixes both kinds of slashes on Windows. This leaves one.
        let path: PathBuf = dolphin_folder.join(path).components().collect();
        if !folders.contains(&path) {
            folders.push(path);
        }
    }
    folders
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::{disc::tests::wii_disc, test_support::TempDir};

    struct Dolphin(TempDir);

    impl Dolphin {
        fn new(settings: &str) -> Self {
            let dir = TempDir::new();
            fs::write(dir.path().join("Dolphin.ini"), settings).unwrap();
            Self(dir)
        }

        fn add(&self, path: &str, bytes: &[u8]) {
            let path = self.0.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }

        fn look(&self) -> GameLibrary {
            GameLibrary::look(&self.0.path().join("Dolphin.ini"), self.0.path()).unwrap()
        }

        fn find(&self, id: &str) -> Option<PathBuf> {
            find_game(&self.0.path().join("Dolphin.ini"), self.0.path(), id).unwrap()
        }

        fn found(&self) -> Vec<&str> {
            let games = self.look().games;
            games.iter().filter(|it| it.found).map(|it| it.id).collect()
        }
    }

    #[test]
    fn finds_skylanders_games_from_any_region() {
        let dolphin = Dolphin::new("[General]\nISOPaths = 2\nISOPath0 = Wii/\nISOPath1 = More\n");
        dolphin.add("Wii/usa.ISO", &wii_disc("SSPE52"));
        dolphin.add("Wii/japan.iso", &wii_disc("SSPJGD"));
        dolphin.add("More/europe.iso", &wii_disc("SK8P52"));
        dolphin.add("More/another game.iso", &wii_disc("RSPE01"));
        dolphin.add("More/Giants.iso", b"not a game");
        dolphin.add("More/giants.txt", &wii_disc("SKYE52"));
        dolphin.add("Elsewhere/giants.iso", &wii_disc("SKYE52"));

        assert_eq!(dolphin.found(), ["SSP", "SK8"]);
        assert_eq!(
            dolphin.find("SK8"),
            Some(dolphin.0.path().join("More/europe.iso"))
        );
        assert_eq!(dolphin.find("SKY"), None);
        assert_eq!(
            serde_json::to_value(&dolphin.look().games[..2]).unwrap(),
            serde_json::json!([
                { "id": "SSP", "name": "Spyro's Adventure", "found": true },
                { "id": "SKY", "name": "Giants", "found": false },
            ])
        );
    }

    #[test]
    fn looks_in_subfolders_only_if_dolphin_does() {
        let settings = "[General]\nISOPaths = 1\nISOPath0 = Games\n";
        for (settings, found) in [
            (settings.to_owned(), &[][..]),
            (format!("{settings}RecursiveISOPaths = True\n"), &["SVX"]),
        ] {
            let dolphin = Dolphin::new(&settings);
            dolphin.add("Games/Wii/Action/deep.iso", &wii_disc("SVXE52"));
            assert_eq!(dolphin.found(), found);
        }
    }

    #[test]
    fn tells_missing_folders_from_empty_ones() {
        let dolphin = Dolphin::new(
            "[General]\nISOPaths = 3\nISOPath0 = \nISOPath1 = Gone\nISOPath2 = Empty\n",
        );
        fs::create_dir(dolphin.0.path().join("Empty")).unwrap();
        let library = dolphin.look();
        let gone = dolphin.0.path().join("Gone");
        assert_eq!(
            library.folders,
            [gone.clone(), dolphin.0.path().join("Empty")]
        );
        assert_eq!(library.unavailable, [gone]);
    }

    #[test]
    fn lists_every_game_before_dolphin_has_any_folders() {
        let dir = TempDir::new();
        let library = GameLibrary::look(&dir.path().join("none.ini"), dir.path()).unwrap();
        assert_eq!(library.games.len(), GAMES.len());
        assert!(library.games.iter().all(|game| !game.found));
        assert_eq!(library.folders, [] as [PathBuf; 0]);
    }
}
