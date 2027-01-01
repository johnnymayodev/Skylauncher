//! The user's figure files: every `.sky` file in their collection folder.

use std::{
    collections::HashMap,
    ffi::OsString,
    fs::{self, File, OpenOptions},
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};

use serde::Serialize;

use crate::{
    catalog, files, lock,
    models::{Base, picture_name},
    portal::{CHARACTER_AT, FIGURE_SIZE, VERSION_AT},
};

/// How many folders deep to look. Collections are often sorted by game and element.
const MAX_DEPTH: usize = 4;

/// Where Skylauncher looks for and saves figure files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FiguresFolder {
    /// Skylauncher's own collection folder, created when the first figure is added.
    Default(PathBuf),
    /// A folder the user chose.
    Custom(PathBuf),
}

impl FiguresFolder {
    fn is_default(&self) -> bool {
        matches!(self, Self::Default(_))
    }

    fn path(&self) -> &Path {
        match self {
            Self::Default(path) | Self::Custom(path) => path,
        }
    }

    fn into_path(self) -> PathBuf {
        match self {
            Self::Default(path) | Self::Custom(path) => path,
        }
    }

    /// Makes sure the folder is ready to write into. Creates the default folder on first
    /// use, but never creates a missing custom folder (such as an unplugged drive).
    fn ensure(&self) -> Result<&Path, String> {
        match self {
            Self::Default(path) => {
                fs::create_dir_all(path)
                    .map_err(|error| format!("Your figures folder couldn't be created: {error}"))?;
                Ok(path)
            }
            Self::Custom(path) => {
                if path.is_dir() {
                    Ok(path)
                } else {
                    Err(
                        "Your figures folder can't be opened. Reconnect its drive, or choose \
                         another folder."
                            .into(),
                    )
                }
            }
        }
    }
}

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
    /// What the real figure stands on, if that's known.
    base: Option<Base>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FigureLibrary {
    /// The chosen folder was moved, deleted, or is on a drive that's not connected.
    Unavailable { folder: PathBuf },
    Ready {
        folder: PathBuf,
        is_default: bool,
        figures: Vec<FigureFile>,
    },
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedFigure {
    pub library: FigureLibrary,
    pub id: String,
    pub name: String,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedFigures {
    pub library: FigureLibrary,
    pub added: usize,
    pub already_here: usize,
    /// File names that couldn't be imported because they aren't valid figure files.
    pub skipped: Vec<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportedFigures {
    pub exported: usize,
}

/// Remembers which file each ID from the last look stands for.
#[derive(Default)]
pub struct KnownFigures(Mutex<HashMap<String, PathBuf>>, OnceLock<Box<Report>>);

type Report = dyn Fn() + Send + Sync;

impl KnownFigures {
    /// Calls `report` after every look that finds other files than the one before it.
    /// There's only one report: later calls do nothing.
    pub fn watch(&self, report: impl Fn() + Send + Sync + 'static) {
        let _ = self.1.set(Box::new(report));
    }

    /// Remembers what a look found.
    fn know(&self, found: HashMap<String, PathBuf>) {
        let is_other = {
            let mut known = lock(&self.0);
            let is_other = *known != found;
            *known = found;
            is_other
        };
        if let (true, Some(report)) = (is_other, self.1.get()) {
            report();
        }
    }

    pub fn look(&self, target: FiguresFolder) -> FigureLibrary {
        let is_default = target.is_default();
        let folder = target.into_path();
        let mut paths = Vec::new();
        if let Err(error) = files::find(&folder, MAX_DEPTH, &["sky"], &mut paths) {
            if is_default && error.kind() == io::ErrorKind::NotFound {
                self.know(HashMap::new());
                return FigureLibrary::Ready {
                    folder,
                    is_default: true,
                    figures: Vec::new(),
                };
            }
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
                    base: who.and_then(|(character, version)| Base::of_figure(character, version)),
                }
            })
            .collect();
        self.know(
            paths
                .into_iter()
                .map(|path| (figure_id(&path), path))
                .collect(),
        );
        FigureLibrary::Ready {
            folder,
            is_default,
            figures,
        }
    }

    /// Creates a new figure from the built-in catalog in `target`.
    pub fn create(&self, target: FiguresFolder, model: &str) -> Result<CreatedFigure, String> {
        let entry = catalog::find(model).ok_or("That Skylander isn't recognized.")?;
        let folder = target.ensure()?;
        let data = catalog::new_figure(entry);
        let path = write_unique(folder, entry.name, &data)?;
        let id = figure_id(&path);
        let name = files::stem(&path);
        let library = self.look(target);
        Ok(CreatedFigure { library, id, name })
    }

    /// Copies existing `.sky` files into `target` without overwriting any that are there.
    pub fn import(
        &self,
        target: FiguresFolder,
        sources: &[PathBuf],
    ) -> Result<ImportedFigures, String> {
        let folder = target.ensure()?;
        let root = fs::canonicalize(folder).ok();
        let mut added = 0;
        let mut already_here = 0;
        let mut skipped = Vec::new();

        for source in sources {
            if is_already_in_collection(source, root.as_deref()) {
                already_here += 1;
                continue;
            }
            let Some(bytes) = read_figure_file(source) else {
                let name = source
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "a file".into());
                skipped.push(name);
                continue;
            };
            let stem = sanitize_stem(&files::stem(source));
            write_unique(folder, &stem, &bytes)?;
            added += 1;
        }

        let library = self.look(target);
        Ok(ImportedFigures {
            library,
            added,
            already_here,
            skipped,
        })
    }

    pub fn path(&self, id: &str) -> Result<PathBuf, String> {
        lock(&self.0)
            .get(id)
            .cloned()
            .ok_or_else(|| "That figure is no longer in your figures folder.".into())
    }

    /// Permanently deletes a figure file from the collection folder and refreshes the list.
    pub fn delete(&self, target: FiguresFolder, path: &Path) -> Result<FigureLibrary, String> {
        match fs::remove_file(path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("The figure couldn't be removed: {error}")),
        }
        Ok(self.look(target))
    }
}

/// Copies a single figure file to `destination` without modifying the original.
pub fn export_file(source: &Path, destination: &Path) -> Result<String, String> {
    let bytes =
        fs::read(source).map_err(|error| format!("That figure couldn't be read: {error}"))?;
    let name = destination
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| format!("{}.sky", files::stem(source)));
    if same_path(source, destination) {
        return Ok(name);
    }
    write_atomic(destination, &bytes)
        .map_err(|error| format!("The figure couldn't be exported: {error}"))?;
    Ok(name)
}

/// Copies every usable `.sky` file from `target` into `destination`, keeping subfolders
/// and never overwriting existing files in `destination`.
pub fn export_all(target: &FiguresFolder, destination: &Path) -> Result<ExportedFigures, String> {
    let source_folder = target.path();
    let mut paths = Vec::new();
    if let Err(error) = files::find(source_folder, MAX_DEPTH, &["sky"], &mut paths) {
        if target.is_default() && error.kind() == io::ErrorKind::NotFound {
            return Err("There are no figures to export.".into());
        }
        return Err(
            "Your figures folder can't be opened. Reconnect its drive, or choose another folder."
                .into(),
        );
    }
    if let (Ok(source_root), Ok(dest_root)) = (
        fs::canonicalize(source_folder),
        fs::canonicalize(destination),
    ) && (dest_root == source_root || dest_root.starts_with(&source_root))
    {
        return Err("Choose a folder outside your figures folder.".into());
    }

    paths.sort();
    let mut exported = 0;
    for path in paths {
        let Some(bytes) = read_figure_file(&path) else {
            continue;
        };
        let relative_parent = path
            .strip_prefix(source_folder)
            .ok()
            .and_then(Path::parent)
            .unwrap_or(Path::new(""));
        let dest_dir = destination.join(relative_parent);
        fs::create_dir_all(&dest_dir)
            .map_err(|error| format!("The figures couldn't be exported: {error}"))?;
        let stem = sanitize_stem(&files::stem(&path));
        write_unique(&dest_dir, &stem, &bytes)
            .map_err(|error| error.replace("saved", "exported"))?;
        exported += 1;
    }

    if exported == 0 {
        return Err("There are no figures to export.".into());
    }
    Ok(ExportedFigures { exported })
}

fn same_path(a: &Path, b: &Path) -> bool {
    matches!(
        (fs::canonicalize(a), fs::canonicalize(b)),
        (Ok(a), Ok(b)) if a == b
    )
}

fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut temporary = OsString::from(path);
    temporary.push(".tmp");
    let result = (|| {
        let mut file = File::create(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

pub fn figure_id(path: &Path) -> String {
    let mut hasher = DefaultHasher::new();
    path.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

fn read_figure_file(path: &Path) -> Option<Vec<u8>> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() != FIGURE_SIZE as u64 {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    (bytes.len() == FIGURE_SIZE).then_some(bytes)
}

fn is_already_in_collection(source: &Path, root: Option<&Path>) -> bool {
    let Some(root) = root else {
        return false;
    };
    let Ok(canonical) = fs::canonicalize(source) else {
        return false;
    };
    let Ok(relative) = canonical.strip_prefix(root) else {
        return false;
    };
    let has_sky_extension = canonical
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("sky"));
    has_sky_extension && relative.components().count() <= MAX_DEPTH + 1
}

/// Writes `bytes` to `<stem>.sky` (or `<stem> 2.sky`, etc.) without overwriting an
/// existing file.
fn write_unique(folder: &Path, stem: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    for copy in 1u32..=10_000 {
        let file_name = if copy == 1 {
            format!("{stem}.sky")
        } else {
            format!("{stem} {copy}.sky")
        };
        let path = folder.join(file_name);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                if let Err(error) = file.write_all(bytes).and_then(|()| file.sync_all()) {
                    drop(file);
                    let _ = fs::remove_file(&path);
                    return Err(format!("The figure couldn't be saved: {error}"));
                }
                return Ok(path);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("The figure couldn't be saved: {error}")),
        }
    }
    Err("Too many figures with that name already exist.".into())
}

fn sanitize_stem(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|ch| {
            if matches!(ch, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || ch.is_control()
            {
                ' '
            } else {
                ch
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.').trim();
    if trimmed.is_empty() || is_windows_reserved(trimmed) {
        "Figure".into()
    } else {
        trimmed.to_owned()
    }
}

fn is_windows_reserved(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || matches!(
            upper.as_bytes(),
            [b'C', b'O', b'M', b'1'..=b'9'] | [b'L', b'P', b'T', b'1'..=b'9']
        )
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
    fn reports_when_a_look_finds_other_files() {
        let dir = TempDir::new();
        let spyro = write_figure(dir.path(), "Spyro", 0x10);
        let known = KnownFigures::default();
        let reports = std::sync::Arc::new(Mutex::new(0));
        let counted = reports.clone();
        known.watch(move || *lock(&counted) += 1);
        let look = || {
            let _ = known.look(FiguresFolder::Custom(dir.path().into()));
            *lock(&reports)
        };

        assert_eq!(look(), 1);
        assert_eq!(look(), 1);
        write_figure(dir.path(), "Hot Dog", 0x68);
        assert_eq!(look(), 2);
        fs::rename(&spyro, dir.path().join("Dark Spyro.sky")).unwrap();
        assert_eq!(look(), 3);
        fs::remove_file(dir.path().join("Hot Dog.sky")).unwrap();
        assert_eq!(look(), 4);
        assert_eq!(look(), 4);
    }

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
        let FigureLibrary::Ready {
            figures,
            is_default,
            ..
        } = known.look(FiguresFolder::Custom(dir.path().into()))
        else {
            panic!("the folder is there");
        };
        assert!(!is_default);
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
        assert_eq!(figures[0].base, None);
        assert_eq!(figures[2].base, Base::of_figure(16, 0x2403));
        assert_eq!(known.path(&figures[1].id), Ok(hot_dog));
        assert!(known.path("../../secret").is_err());
    }

    #[test]
    fn a_missing_custom_folder_is_unavailable_but_an_uncreated_default_is_empty() {
        let dir = TempDir::new();
        let known = KnownFigures::default();
        let default = dir.path().join("collection");
        assert_eq!(
            known.look(FiguresFolder::Default(default.clone())),
            FigureLibrary::Ready {
                folder: default,
                is_default: true,
                figures: Vec::new(),
            }
        );
        let custom = dir.path().join("unplugged drive");
        assert_eq!(
            known.look(FiguresFolder::Custom(custom.clone())),
            FigureLibrary::Unavailable { folder: custom }
        );
    }

    #[test]
    fn creating_figures_makes_the_default_folder_and_never_overwrites() {
        let dir = TempDir::new();
        let known = KnownFigures::default();
        let folder = dir.path().join("collection");

        let first = known
            .create(FiguresFolder::Default(folder.clone()), "16")
            .unwrap();
        assert_eq!(first.name, "Spyro");
        assert!(folder.join("Spyro.sky").is_file());

        let second = known
            .create(FiguresFolder::Default(folder.clone()), "16")
            .unwrap();
        assert_eq!(second.name, "Spyro 2");
        assert_ne!(first.id, second.id);
        let first_bytes = fs::read(known.path(&first.id).unwrap()).unwrap();
        let second_bytes = fs::read(known.path(&second.id).unwrap()).unwrap();
        assert_eq!(first_bytes.len(), FIGURE_SIZE);
        assert_eq!(second_bytes.len(), FIGURE_SIZE);
        assert_ne!(first_bytes[..4], second_bytes[..4]);

        let FigureLibrary::Ready { figures, .. } = second.library else {
            panic!("should be ready");
        };
        assert_eq!(figures.len(), 2);
        assert!(figures.iter().all(|f| f.usable && f.character == Some(16)));
    }

    #[test]
    fn creating_rejects_unknown_characters_and_missing_custom_folders() {
        let dir = TempDir::new();
        let known = KnownFigures::default();
        assert!(
            known
                .create(
                    FiguresFolder::Default(dir.path().join("collection")),
                    "9999"
                )
                .is_err()
        );
        let missing = dir.path().join("gone");
        assert!(
            known
                .create(FiguresFolder::Custom(missing.clone()), "16")
                .is_err()
        );
        assert!(!missing.exists());
    }

    #[test]
    fn importing_copies_valid_files_skips_bad_ones_and_keeps_existing_files() {
        let dir = TempDir::new();
        let collection = dir.path().join("collection");
        let incoming = dir.path().join("incoming");
        fs::create_dir_all(&incoming).unwrap();

        let known = KnownFigures::default();
        let existing = known
            .create(FiguresFolder::Default(collection.clone()), "16")
            .unwrap();
        let existing_bytes = fs::read(collection.join("Spyro.sky")).unwrap();

        let new_spyro = write_figure(&incoming, "Spyro", 16);
        let gill = write_figure(&incoming, "Gill Grunt", 14);
        let broken = incoming.join("Broken.sky");
        fs::write(&broken, "not a figure").unwrap();

        let result = known
            .import(
                FiguresFolder::Default(collection.clone()),
                &[collection.join("Spyro.sky"), new_spyro, gill, broken],
            )
            .unwrap();

        assert_eq!(result.added, 2);
        assert_eq!(result.already_here, 1);
        assert_eq!(result.skipped, ["Broken.sky"]);
        // Original Spyro.sky was not overwritten.
        assert_eq!(
            fs::read(collection.join("Spyro.sky")).unwrap(),
            existing_bytes
        );
        assert!(collection.join("Spyro 2.sky").is_file());
        assert!(collection.join("Gill Grunt.sky").is_file());
        let FigureLibrary::Ready { figures, .. } = result.library else {
            panic!("should be ready");
        };
        assert_eq!(figures.len(), 3);
        assert!(known.path(&existing.id).is_ok());
    }

    #[test]
    fn deleting_removes_the_file_and_updates_the_library() {
        let dir = TempDir::new();
        let collection = dir.path().join("collection");
        let known = KnownFigures::default();
        let spyro = known
            .create(FiguresFolder::Default(collection.clone()), "16")
            .unwrap();
        let gill = known
            .create(FiguresFolder::Default(collection.clone()), "14")
            .unwrap();
        let spyro_path = known.path(&spyro.id).unwrap();

        let library = known
            .delete(FiguresFolder::Default(collection.clone()), &spyro_path)
            .unwrap();
        assert!(!spyro_path.exists());
        assert!(known.path(&spyro.id).is_err());
        assert!(known.path(&gill.id).is_ok());
        let FigureLibrary::Ready { figures, .. } = library else {
            panic!("should be ready");
        };
        assert_eq!(figures.len(), 1);
        assert_eq!(figures[0].name, "Gill Grunt");
    }

    #[test]
    fn exporting_copies_single_figures_and_whole_collections_safely() {
        let dir = TempDir::new();
        let collection = dir.path().join("collection");
        let sub = collection.join("Water");
        fs::create_dir_all(&sub).unwrap();
        let spyro = write_figure(&collection, "Spyro", 16);
        let gill = write_figure(&sub, "Gill Grunt", 14);
        fs::write(collection.join("Broken.sky"), "too short").unwrap();

        // Single export copies bytes and tolerates exporting onto itself.
        let single = dir.path().join("backup").join("My Spyro.sky");
        assert_eq!(export_file(&spyro, &single), Ok("My Spyro.sky".into()));
        assert_eq!(fs::read(&single).unwrap(), fs::read(&spyro).unwrap());
        assert_eq!(export_file(&spyro, &spyro), Ok("Spyro.sky".into()));
        assert_eq!(fs::read(&spyro).unwrap().len(), FIGURE_SIZE);

        // Exporting all into the same folder or a subfolder inside it is refused.
        let target = FiguresFolder::Custom(collection.clone());
        assert!(export_all(&target, &collection).is_err());
        assert!(export_all(&target, &sub).is_err());

        // Exporting all copies usable figures with subfolders, skips damaged files,
        // and does not overwrite existing files in the destination.
        let dest = dir.path().join("all-backup");
        fs::create_dir_all(&dest).unwrap();
        fs::write(dest.join("Spyro.sky"), "keep existing").unwrap();

        let result = export_all(&target, &dest).unwrap();
        assert_eq!(result, ExportedFigures { exported: 2 });
        assert_eq!(fs::read(dest.join("Spyro.sky")).unwrap(), b"keep existing");
        assert_eq!(
            fs::read(dest.join("Spyro 2.sky")).unwrap(),
            fs::read(&spyro).unwrap()
        );
        assert_eq!(
            fs::read(dest.join("Water").join("Gill Grunt.sky")).unwrap(),
            fs::read(&gill).unwrap()
        );
        assert!(!dest.join("Broken.sky").exists());
    }
}
