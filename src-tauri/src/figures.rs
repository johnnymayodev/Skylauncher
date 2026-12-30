//! The user's figure files: every `.sky` file in a folder they choose.

use std::{
    collections::HashMap,
    fs::{self, File},
    hash::{DefaultHasher, Hash, Hasher},
    io::Read,
    path::{Path, PathBuf},
    sync::Mutex,
};

use serde::Serialize;

use crate::{
    files, lock,
    models::picture_name,
    portal::{CHARACTER_AT, FIGURE_SIZE, VERSION_AT},
};

/// How many folders deep to look. Collections are often sorted by game and element.
const MAX_DEPTH: usize = 4;

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FigureFile {
    /// Stands in for the path, which the frontend never handles.
    id: String,
    name: String,
    /// The folders it's in, inside the chosen one.
    group: Option<String>,
    /// Whether the file has the right size to be a figure.
    usable: bool,
    /// Who it is, as a number that games know them by.
    character: Option<u16>,
    /// The name of its picture in `models`, if one was made.
    model: Option<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FigureLibrary {
    NoFolder,
    /// The chosen folder was moved, deleted, or is on a drive that's not connected.
    Unavailable {
        folder: PathBuf,
    },
    Ready {
        folder: PathBuf,
        figures: Vec<FigureFile>,
    },
}

/// Remembers which file each ID from the last look stands for.
#[derive(Default)]
pub struct KnownFigures(Mutex<HashMap<String, PathBuf>>);

impl KnownFigures {
    pub fn look(&self, folder: Option<PathBuf>) -> FigureLibrary {
        let Some(folder) = folder else {
            return FigureLibrary::NoFolder;
        };
        let mut paths = Vec::new();
        if files::find(&folder, MAX_DEPTH, &["sky"], &mut paths).is_err() {
            return FigureLibrary::Unavailable { folder };
        }
        paths.sort_by_cached_key(|path| (files::stem(path).to_lowercase(), path.clone()));
        let figures = paths
            .iter()
            .map(|path| {
                let who = who(path);
                FigureFile {
                    id: figure_id(path),
                    name: files::stem(path),
                    group: group(&folder, path),
                    usable: fs::metadata(path).is_ok_and(|file| file.len() == FIGURE_SIZE as u64),
                    character: who.map(|(character, _)| character),
                    model: who.map(|(character, version)| picture_name(character, version)),
                }
            })
            .collect();
        *lock(&self.0) = paths
            .into_iter()
            .map(|path| (figure_id(&path), path))
            .collect();
        FigureLibrary::Ready { folder, figures }
    }

    pub fn path(&self, id: &str) -> Result<PathBuf, String> {
        lock(&self.0)
            .get(id)
            .cloned()
            .ok_or_else(|| "That figure is no longer in your figures folder.".into())
    }
}

pub fn figure_id(path: &Path) -> String {
    let mut hasher = DefaultHasher::new();
    path.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// The character and its version. Reads only the start of the file, because a collection
/// can have hundreds.
fn who(path: &Path) -> Option<(u16, u16)> {
    let mut start = [0; VERSION_AT + 2];
    File::open(path).ok()?.read_exact(&mut start).ok()?;
    let number = |at: usize| u16::from_le_bytes([start[at], start[at + 1]]);
    Some((number(CHARACTER_AT), number(VERSION_AT)))
}

fn group(folder: &Path, figure: &Path) -> Option<String> {
    let folders: Vec<_> = figure
        .strip_prefix(folder)
        .ok()?
        .parent()?
        .iter()
        .map(|name| name.to_string_lossy())
        .collect();
    (!folders.is_empty()).then(|| folders.join(" / "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{TempDir, write_figure};

    #[test]
    fn lists_figures_in_folders_and_marks_damaged_ones() {
        let dir = TempDir::new();
        let fire = dir.path().join("Giants").join("Fire");
        fs::create_dir_all(&fire).unwrap();
        let spyro = write_figure(dir.path(), "spyro", 0x10);
        let mut legendary = fs::read(&spyro).unwrap();
        legendary[VERSION_AT..][..2].copy_from_slice(&[0x03, 0x24]);
        fs::write(&spyro, legendary).unwrap();
        let hot_dog = write_figure(&fire, "Hot Dog", 0x68);
        fs::write(dir.path().join("Broken.SKY"), "too short").unwrap();
        fs::write(dir.path().join("Spyro.sky.tmp"), "").unwrap();
        fs::write(dir.path().join("notes.txt"), "").unwrap();

        let known = KnownFigures::default();
        let FigureLibrary::Ready { figures, .. } = known.look(Some(dir.path().into())) else {
            panic!("the folder is there");
        };
        let shown: Vec<_> = figures
            .iter()
            .map(|f| {
                let group = f.group.as_deref();
                (f.name.as_str(), group, f.usable, f.model.as_deref())
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("Broken", None, false, None),
                ("Hot Dog", Some("Giants / Fire"), true, Some("104")),
                ("spyro", None, true, Some("16-legendary")),
            ]
        );
        assert_eq!(known.path(&figures[1].id), Ok(hot_dog));
        assert!(known.path("../../secret").is_err());
    }

    #[test]
    fn a_missing_folder_is_not_an_empty_one() {
        let dir = TempDir::new();
        let known = KnownFigures::default();
        assert_eq!(known.look(None), FigureLibrary::NoFolder);
        let folder = dir.path().join("unplugged drive");
        assert_eq!(
            known.look(Some(folder.clone())),
            FigureLibrary::Unavailable { folder }
        );
    }
}
