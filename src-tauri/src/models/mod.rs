//! Pictures and 3D models of whole figures, made from the characters in the user's own
//! games.
//!
//! The games have every character as a shape with textures, and the pose of its figure.
//! Skylauncher makes them on the user's computer when they ask for it, and keeps them
//! there. It doesn't come with any, and neither does its repository.

mod archive;
mod base;
mod body;
mod draw;
mod glb;
mod havok;
mod scene;
mod space;
mod texture;
mod trap;

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
};

use serde::{Deserialize, Serialize};

#[cfg(test)]
pub use archive::tests::archive as archive_of;
pub use archive::unpack_largest;
pub use base::{Base, Element};
pub use texture::each_pixel;

use crate::{dolphin_tool, files, lock};

/// The games that the pictures are made from, as in `library::GAMES`.
pub const GAMES: [&str; 2] = ["SSP", TRAP_TEAM];
/// Only its traps are used. The code can read its characters and those of Giants (`SKY`)
/// too, but their pictures haven't been checked yet.
const TRAP_TEAM: &str = "SK8";
/// The numbers that traps have as characters. Each is an element, and the last is Kaos.
const TRAPS: std::ops::RangeInclusive<u16> = 210..=KAOS_TRAP;
const KAOS_TRAP: u16 = 220;
/// The folder with the characters, on the discs.
const FOLDER: &str = "character";
/// Goes up when the pictures or models get better, so that users can make them again.
const VERSION: u32 = 2;
const RECORD: &str = "made.json";
/// What the files from a disc and the new pictures need while they're being made. Trap Team
/// has the most, almost 1 GB.
const SPACE_NEEDED: u64 = 3 << 29;

/// Which picture a figure has. Some characters have a figure with other colors too.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Model {
    character: u16,
    /// Traps of the same element have different shapes. For everything else it's zero.
    shape: u8,
    colors: Colors,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Colors {
    Usual,
    /// Such as Dark or Nitro. No character has more than one of these in the games.
    Special,
    Legendary,
}

impl Model {
    /// From two numbers in a figure's memory: the character, and which version it is.
    fn of_figure(character: u16, version: u16) -> Self {
        /// Marks figures in other colors that the games show too.
        const OTHER_COLORS: u16 = 0x0400;
        let [shape, _] = version.to_le_bytes();
        if TRAPS.contains(&character) {
            let shape = match (character, shape) {
                // The Life Toucan has another number in the game's files.
                (217, 1) => 3,
                _ => shape,
            };
            let is_legendary = version & OTHER_COLORS != 0 && character != KAOS_TRAP;
            return Self::trap(character, shape, is_legendary);
        }
        let (character, colors) = match character {
            // The first of them had characters of their own.
            28 => (16, Colors::Special),
            404 | 416 | 419 | 430 => (character - 400, Colors::Legendary),
            _ if version & OTHER_COLORS == 0 => (character, Colors::Usual),
            _ => match shape {
                2 => (character, Colors::Special),
                3 => (character, Colors::Legendary),
                _ => (character, Colors::Usual),
            },
        };
        Self::of_character(character, colors)
    }

    fn of_character(character: u16, colors: Colors) -> Self {
        Self {
            character,
            shape: 0,
            colors,
        }
    }

    fn trap(character: u16, shape: u8, is_legendary: bool) -> Self {
        Self {
            character,
            shape,
            colors: if is_legendary {
                Colors::Legendary
            } else {
                Colors::Usual
            },
        }
    }

    fn is_trap(self) -> bool {
        TRAPS.contains(&self.character)
    }

    /// From the name of a file on a disc, like `016_Spyro_Legendary` or `Crystal_211_06`.
    fn of_file(name: &str) -> Option<Self> {
        const SPECIAL: [&str; 11] = [
            "Alt",
            "Dark",
            "Easter",
            "Enchanted",
            "Jade",
            "Jolly",
            "Nitro",
            "QuickDraw",
            "Red",
            "Springtime",
            "Winterfest",
        ];
        /// Not the character itself, or not as its figure.
        const OTHERS: [&str; 6] = [
            "musicmini",
            "IGC",
            "Sniper",
            "Harvester",
            "Alt2014",
            "Repose2014",
        ];
        let mut words = name.split('_');
        if let Some(trap) = name.strip_prefix("Crystal_") {
            let (character, shape) = trap.split_once('_')?;
            let character = character.parse().ok().filter(|it| TRAPS.contains(it))?;
            let (shape, is_legendary) = match shape.strip_suffix("_Legendary") {
                Some(shape) => (shape, true),
                None => (shape, false),
            };
            return Some(Self::trap(character, shape.parse().ok()?, is_legendary));
        }
        let number: u16 = words.next()?.parse().ok()?;
        let words: Vec<_> = words.collect();
        let has = |word: &str| words.iter().any(|it| it.eq_ignore_ascii_case(word));
        let character = match number {
            0..=32 | 100..=115 | 450..=485 | 3000..=3015 => number,
            // The halves of Swap Force's figures. Trap Team's villains have the same
            // numbers as the lower ones.
            1000..=1015 if has("Bot") => number,
            2000..=2015 if has("Top") => number,
            494..=509 => mini(number),
            _ => return None,
        };
        if words.is_empty() || OTHERS.into_iter().any(has) {
            return None;
        }
        let colors = if has("Legendary") {
            Colors::Legendary
        } else if SPECIAL.into_iter().any(has) {
            Colors::Special
        } else {
            Colors::Usual
        };
        Some(Self::of_character(character, colors))
    }

    /// Also the name of the picture's file.
    fn name(self) -> String {
        let colors = match self.colors {
            Colors::Usual => "",
            Colors::Special => "-special",
            Colors::Legendary => "-legendary",
        };
        if self.is_trap() {
            format!("{}-{}{colors}", self.character, self.shape)
        } else {
            format!("{}{colors}", self.character)
        }
    }
}

/// The number in the figure of a Mini. Trap Team's files have others.
fn mini(file: u16) -> u16 {
    match file {
        494 => 543, // Eye-Small
        495 => 505, // Terrabite
        496 => 542, // Mini Jini
        497 => 540, // Barkley
        498 => 514, // Gill Runt
        499 => 526, // Whisper Elf
        500 => 541, // Thumpling
        501 => 519, // Trigger Snappy
        505 => 510, // Drobit
        // Bop, Spry, Hijinx, Breeze, Weeruptor, Pet Vac and Small Fry.
        _ => file,
    }
}

/// The name of a figure's picture, whether or not it was made.
pub fn picture_name(character: u16, version: u16) -> String {
    Model::of_figure(character, version).name()
}

/// What was made, kept beside the pictures.
#[derive(Default, Serialize, Deserialize)]
struct Record {
    version: u32,
    games: Vec<String>,
}

impl Record {
    fn read(folder: &Path) -> Self {
        fs::read(folder.join(RECORD))
            .ok()
            .and_then(|record| serde_json::from_slice(&record).ok())
            .unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Progress {
    /// The ID of the game that's being read.
    game: &'static str,
    done: usize,
    /// Zero while the characters are copied from the disc.
    total: usize,
}

/// What the user can do about the pictures, as the frontend shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelStatus {
    games: Vec<ModelGame>,
    /// The names of the pictures there are.
    pictures: Vec<String>,
    /// The names of the pictures that have a 3D model too. The first version of
    /// Skylauncher that made pictures didn't make any.
    models: Vec<String>,
    /// Changes with the pictures, so that old ones aren't shown.
    made_at: u64,
    /// Whether this version of Skylauncher makes better ones.
    outdated: bool,
    making: Option<Progress>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ModelGame {
    id: &'static str,
    /// Whether Dolphin has it.
    found: bool,
    /// Whether the pictures were made with it.
    used: bool,
}

/// The pictures in the app's own folder, and the work on them.
#[derive(Default)]
pub struct FigureModels(Mutex<Option<Progress>>);

impl FigureModels {
    /// `found` says which games Dolphin has.
    pub fn status(&self, folder: &Path, found: &[&str]) -> ModelStatus {
        let record = Record::read(folder);
        let names = |extension| {
            let mut paths = Vec::new();
            let _ = files::find(folder, 0, &[extension], &mut paths);
            let mut names: Vec<_> = paths.iter().map(|path| files::stem(path)).collect();
            names.sort();
            names
        };
        let pictures = names("png");
        let made_at = fs::metadata(folder.join(RECORD))
            .and_then(|record| record.modified())
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |time| time.as_secs());
        ModelStatus {
            games: GAMES
                .into_iter()
                .map(|id| ModelGame {
                    id,
                    found: found.contains(&id),
                    used: record.games.iter().any(|game| game == id),
                })
                .collect(),
            outdated: !pictures.is_empty() && record.version < VERSION,
            pictures,
            models: names("glb"),
            made_at,
            making: lock(&self.0).clone(),
        }
    }

    /// Makes the pictures from `discs`, each with the ID of its game. The ones there are
    /// stay until all new ones are done. `free` is the space on the drive of `temporary`, if
    /// that's known, and nothing happens if there isn't enough.
    pub fn make(
        &self,
        discs: &[(&'static str, PathBuf)],
        dolphin: &Path,
        folder: &Path,
        temporary: &Path,
        free: Option<u64>,
        changed: impl Fn() + Sync,
    ) -> Result<(), String> {
        let first = discs
            .first()
            .ok_or("Neither Spyro's Adventure nor Trap Team is in Dolphin's game folders.")?;
        let tool = dolphin_tool::beside(dolphin).ok_or(
            "This copy of Dolphin doesn't have DolphinTool.exe, which Skylauncher needs to \
             read your games. Get Dolphin again from its website.",
        )?;
        if free.is_some_and(|free| free < SPACE_NEEDED) {
            return Err(
                "This needs 1.5 GB of free space on your PC. Free some up, then try again.".into(),
            );
        }
        let _working = self.start(first.0, &changed)?;
        let new = temporary.join("pictures");
        let _ = fs::remove_dir_all(temporary);
        let result = self.make_all(
            discs,
            &tool,
            folder,
            &new,
            &temporary.join("disc"),
            &changed,
        );
        let result = result.and_then(|()| {
            replace_folder(folder, &new)
                .map_err(|error| format!("The pictures couldn't be saved: {error}"))
        });
        let _ = fs::remove_dir_all(temporary);
        result
    }

    /// Only one at a time. The work ends when the result is dropped.
    fn start(&self, game: &'static str, changed: &dyn Fn()) -> Result<Working<'_>, String> {
        let mut making = lock(&self.0);
        if making.is_some() {
            return Err("The pictures are already being made.".into());
        }
        *making = Some(Progress {
            game,
            done: 0,
            total: 0,
        });
        drop(making);
        changed();
        Ok(Working(self))
    }

    fn make_all(
        &self,
        discs: &[(&'static str, PathBuf)],
        tool: &Path,
        folder: &Path,
        new: &Path,
        temporary: &Path,
        changed: &(impl Fn() + Sync),
    ) -> Result<(), String> {
        let not_saved = |error| format!("The pictures couldn't be saved: {error}");
        fs::create_dir_all(new).map_err(not_saved)?;
        let mut made = BTreeSet::new();
        let mut games = Vec::new();
        for (game, disc) in discs {
            let report = |done, total| {
                *lock(&self.0) = Some(Progress { game, done, total });
                changed();
            };
            report(0, 0);
            let from_disc = dolphin_tool::with_files(tool, disc, FOLDER, temporary, |files| {
                let mut wanted = characters(files);
                wanted.retain(|model, _| {
                    !made.contains(model) && (*game != TRAP_TEAM || model.is_trap())
                });
                Some(make_pictures(&wanted, new, report))
            })
            .unwrap_or_default();
            if !from_disc.is_empty() {
                games.push((*game).to_owned());
            }
            made.extend(from_disc);
        }
        if made.is_empty() {
            return Err(
                "No figures could be read from your game. The file may be damaged, or the disk \
                 may be full."
                    .into(),
            );
        }
        let record = keep_others(folder, new, games).map_err(not_saved)?;
        let record = serde_json::to_vec(&record).map_err(|error| error.to_string())?;
        fs::write(new.join(RECORD), record).map_err(not_saved)
    }

    pub fn remove(&self, folder: &Path) -> Result<(), String> {
        let making = lock(&self.0);
        if making.is_some() {
            return Err("The pictures are being made. Wait until that's done.".into());
        }
        match fs::remove_dir_all(folder) {
            Err(error) if folder.exists() => {
                Err(format!("The pictures couldn't be removed: {error}"))
            }
            _ => Ok(()),
        }
    }
}

struct Working<'a>(&'a FigureModels);

impl Drop for Working<'_> {
    fn drop(&mut self) {
        *lock(&self.0.0) = None;
    }
}

/// Takes over what's in `folder` from games that couldn't be read now, such as one on a
/// drive that isn't connected. `games` were read.
fn keep_others(folder: &Path, new: &Path, mut games: Vec<String>) -> std::io::Result<Record> {
    let old = Record::read(folder);
    let count = games.len();
    for game in old.games {
        if !games.contains(&game) {
            games.push(game);
        }
    }
    if games.len() == count {
        return Ok(Record {
            version: VERSION,
            games,
        });
    }
    for file in fs::read_dir(folder)? {
        let file = file?;
        let to = new.join(file.file_name());
        if !to.exists() {
            fs::copy(file.path(), to)?;
        }
    }
    Ok(Record {
        version: old.version,
        games,
    })
}

fn replace_folder(folder: &Path, new: &Path) -> std::io::Result<()> {
    if folder.exists() {
        fs::remove_dir_all(folder)?;
    }
    if let Some(parent) = folder.parent() {
        fs::create_dir_all(parent)?;
    }
    if fs::rename(new, folder).is_ok() {
        return Ok(());
    }
    // They're on different drives.
    fs::create_dir_all(folder)?;
    for file in fs::read_dir(new)? {
        let file = file?;
        fs::copy(file.path(), folder.join(file.file_name()))?;
    }
    Ok(())
}

/// The files with characters in a folder from a disc.
fn characters(folder: &Path) -> BTreeMap<Model, PathBuf> {
    let mut paths = Vec::new();
    let _ = files::find(folder, 5, &["bld"], &mut paths);
    paths.sort();
    let mut characters = BTreeMap::new();
    for path in paths {
        if let Some(model) = Model::of_file(&files::stem(&path)) {
            characters.entry(model).or_insert(path);
        }
    }
    characters
}

/// Makes a picture and a model of every character it can. The others keep their portrait or initials.
fn make_pictures(
    characters: &BTreeMap<Model, PathBuf>,
    folder: &Path,
    report: impl Fn(usize, usize) + Sync,
) -> Vec<Model> {
    let characters: Vec<_> = characters.iter().collect();
    let (next, done) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let made = Mutex::new(Vec::new());
    report(0, characters.len());
    // Half of the computer, so that it stays usable.
    let threads = thread::available_parallelism().map_or(1, |all| all.get().div_ceil(2));
    thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some((model, path)) = characters.get(next.fetch_add(1, Ordering::Relaxed))
                {
                    let saved = fs::read(path)
                        .ok()
                        .and_then(|file| Made::new(&file, **model))
                        .and_then(|made| made.save(folder, &model.name()).ok());
                    if saved.is_some() {
                        lock(&made).push(**model);
                    }
                    report(done.fetch_add(1, Ordering::Relaxed) + 1, characters.len());
                }
            });
        }
    });
    made.into_inner().unwrap_or_default()
}

/// The files of one figure.
struct Made {
    png: Vec<u8>,
    glb: Vec<u8>,
}

impl Made {
    /// From a file with a character or a trap from a disc.
    fn new(file: &[u8], model: Model) -> Option<Self> {
        let scene = scene::Scene::new(unpack_largest(file)?)?;
        let parts = if model.is_trap() {
            trap::read(&scene)?
        } else {
            body::read(&scene, model.character)?
        };
        let picture = draw::draw(&parts)?;
        Some(Self {
            png: png(picture.width, picture.height, &picture.pixels)?,
            glb: glb::save(&parts)?,
        })
    }

    fn save(&self, folder: &Path, name: &str) -> std::io::Result<()> {
        fs::write(folder.join(format!("{name}.glb")), &self.glb)?;
        // Last, because this is the one that counts as made.
        fs::write(folder.join(format!("{name}.png")), &self.png)
    }
}

/// `pixels` has the red, green, blue and opacity of each.
pub fn png(width: usize, height: usize, pixels: &[u8]) -> Option<Vec<u8>> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(
        &mut file,
        u32::try_from(width).ok()?,
        u32::try_from(height).ok()?,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(pixels).ok()?;
    writer.finish().ok()?;
    Some(file)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Picture,
    Model,
}

/// The file of a picture, or of a model if the name ends in `.glb`. `None` for anything
/// that isn't the name of one, because the name comes from the frontend.
pub fn made_file(folder: &Path, name: &str) -> Option<(PathBuf, Kind)> {
    let (name, kind, extension) = match name.strip_suffix(".glb") {
        Some(name) => (name, Kind::Model, "glb"),
        None => (name, Kind::Picture, "png"),
    };
    let safe =
        |letter: u8| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == b'-';
    (!name.is_empty() && name.bytes().all(safe))
        .then(|| (folder.join(format!("{name}.{extension}")), kind))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    #[test]
    fn figures_and_files_of_the_same_character_have_the_same_name() {
        for (character, version, file) in [
            (16, 0x0000, "016_Spyro"),
            (16, 0x3810, "016_Spyro"),
            (16, 0x2C02, "016_Spyro_Dark"),
            (28, 0x0000, "016_Spyro_Dark"),
            (416, 0x0000, "016_Spyro_Legendary"),
            (15, 0x1C03, "015_Yeti_Legendary"),
            // Golden, but the same as usual in the games.
            (11, 0x1802, "011_Archer"),
            (108, 0x1402, "108_Alchemist_Red"),
            (113, 0x1206, "113_Myconman"),
            (475, 0x3000, "475_Shamrock"),
            (540, 0x3402, "497_Mini_Barkley_Alt"),
            (505, 0x3000, "495_Mini_Terrabite"),
            (510, 0x3000, "505_Mini_Drobot"),
            (1010, 0x2402, "1010_MagnaCharge_Bot_Nitro"),
            (2012, 0x2403, "2012_NightShift_Top_Legendary"),
            (210, 0x3008, "Crystal_210_08"),
            (211, 0x3406, "Crystal_211_06_Legendary"),
            (217, 0x3001, "Crystal_217_03"),
            (220, 0x351F, "Crystal_220_31"),
        ] {
            assert_eq!(
                Some(Model::of_figure(character, version)),
                Model::of_file(file),
                "{file}"
            );
        }
        assert_eq!(picture_name(416, 0), "16-legendary");
        assert_eq!(picture_name(28, 0), "16-special");
        assert_eq!(picture_name(3220, 0x4000), "3220");
        assert_eq!(picture_name(210, 0x3008), "210-8");
        assert_eq!(picture_name(211, 0x3406), "211-6-legendary");
    }

    #[test]
    fn files_that_are_not_a_figure_are_left_out() {
        for file in [
            "031_musicmini",
            "099_Debug_Minion",
            "113_Sniper",
            "475_Life_Harvester",
            "108_Alchemist_Alt2014",
            "1012_BirdCopter",
            "1113_Thrasher_ALT",
            "CardGame_Deck_023",
            "Crystal_210",
            "Crystal_210_Base",
            "Crystal_016_01",
            "016",
            "",
        ] {
            assert_eq!(Model::of_file(file), None, "{file}");
        }
    }

    #[test]
    fn only_names_of_pictures_lead_to_a_file() {
        let folder = Path::new("figures");
        assert_eq!(
            made_file(folder, "16-special"),
            Some((folder.join("16-special.png"), Kind::Picture))
        );
        assert_eq!(
            made_file(folder, "16.glb"),
            Some((folder.join("16.glb"), Kind::Model))
        );
        for name in [
            "",
            "../settings",
            "a/b",
            "a\\b",
            "C:",
            "made.json",
            ".glb",
            "../16.glb",
            "16.glb.glb",
            "%2e%2e",
        ] {
            assert_eq!(made_file(folder, name), None, "{name}");
        }
    }

    #[test]
    fn a_failed_try_keeps_the_pictures_there_are() {
        let dir = TempDir::new();
        let (folder, temporary) = (dir.path().join("figures"), dir.path().join("temporary"));
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("16.png"), "a picture").unwrap();
        let record = format!(r#"{{"version":{VERSION},"games":["SSP"]}}"#);
        fs::write(folder.join(RECORD), record).unwrap();
        let models = FigureModels::default();
        let dolphin = dir.path().join("Dolphin.exe");
        let discs = [("SSP", dir.path().join("game.iso"))];
        let changes = AtomicUsize::new(0);
        let make_with = |discs: &[_], free| {
            models.make(discs, &dolphin, &folder, &temporary, free, || {
                changes.fetch_add(1, Ordering::Relaxed);
            })
        };
        let make = |discs: &[_]| make_with(discs, None);

        assert!(make(&[]).unwrap_err().contains("game folders"));
        assert!(make(&discs).unwrap_err().contains("DolphinTool.exe"));
        // A tool that doesn't start.
        fs::write(dir.path().join("DolphinTool.exe"), "").unwrap();
        let full = make_with(&discs, Some(SPACE_NEEDED - 1)).unwrap_err();
        assert!(full.contains("free space"));
        // It didn't even start.
        assert_eq!(changes.load(Ordering::Relaxed), 0);
        assert!(make(&discs).unwrap_err().contains("No figures"));
        let enough = make_with(&discs, Some(SPACE_NEEDED)).unwrap_err();
        assert!(enough.contains("No figures"));
        assert!(changes.into_inner() > 0);
        assert!(!temporary.exists());

        let status = models.status(&folder, &["SSP"]);
        assert_eq!(status.pictures, ["16"]);
        assert!(status.models.is_empty());
        assert_eq!(status.making, None);
        assert!(!status.outdated && status.made_at > 0);
        let games = status.games.iter().map(|it| (it.id, it.found, it.used));
        assert!(games.eq([("SSP", true, true), ("SK8", false, false)]));

        models.remove(&folder).unwrap();
        models.remove(&folder).unwrap();
        assert!(models.status(&folder, &[]).pictures.is_empty());
    }

    #[test]
    fn new_pictures_replace_the_old_ones() {
        let dir = TempDir::new();
        let (folder, new) = (dir.path().join("app/figures"), dir.path().join("new"));
        for name in ["1", "2"] {
            fs::create_dir(&new).unwrap();
            fs::write(new.join(format!("{name}.png")), name).unwrap();
            replace_folder(&folder, &new).unwrap();
        }
        let status = FigureModels::default().status(&folder, &[]);
        assert_eq!(status.pictures, ["2"]);
        // They have no record, so they're from an unknown version.
        assert!(status.outdated);
    }

    #[test]
    fn pictures_from_a_game_that_is_gone_stay() {
        let dir = TempDir::new();
        let (folder, new) = (dir.path().join("figures"), dir.path().join("new"));
        fs::create_dir(&folder).unwrap();
        fs::create_dir(&new).unwrap();
        fs::write(folder.join(RECORD), r#"{"version":1,"games":["SSP"]}"#).unwrap();
        for (folder, name) in [(&folder, "16"), (&folder, "210-8"), (&new, "210-8")] {
            fs::write(
                folder.join(format!("{name}.png")),
                folder.to_string_lossy().as_bytes(),
            )
            .unwrap();
        }

        let record = keep_others(&folder, &new, vec!["SSP".into()]).unwrap();
        assert_eq!((record.version, record.games.len()), (VERSION, 1));
        assert!(!new.join("16.png").exists());

        let record = keep_others(&folder, &new, vec!["SK8".into()]).unwrap();
        assert_eq!(
            (record.version, record.games),
            (1, vec!["SK8".into(), "SSP".into()])
        );
        assert!(new.join("16.png").exists());
        let kept = fs::read_to_string(new.join("210-8.png")).unwrap();
        assert_eq!(kept, new.to_string_lossy());
    }

    #[test]
    fn work_happens_once_at_a_time() {
        let dir = TempDir::new();
        let models = FigureModels::default();
        let working = models.start("SSP", &|| {}).unwrap();
        assert!(models.start("SSP", &|| {}).is_err());
        assert!(models.remove(dir.path()).is_err());
        drop(working);
        assert!(models.start("SSP", &|| {}).is_ok());
    }

    /// Set `SKYLAUNCHER_GAMES` to a folder with Spyro's Adventure and Trap Team, and
    /// `SKYLAUNCHER_DOLPHIN` to `Dolphin.exe`. The pictures go to `SKYLAUNCHER_PICTURES` if
    /// it's set.
    #[test]
    #[ignore = "needs the real games"]
    fn makes_every_picture_from_the_real_games() {
        let path = |name| PathBuf::from(std::env::var_os(name).expect(name));
        let dir = TempDir::new();
        let mut files = Vec::new();
        files::find(
            &path("SKYLAUNCHER_GAMES"),
            0,
            &crate::disc::EXTENSIONS,
            &mut files,
        )
        .unwrap();
        let discs: Vec<_> = GAMES
            .into_iter()
            .filter_map(|game| {
                let is_it = |file: &&PathBuf| {
                    crate::disc::wii_game_id(file).is_some_and(|id| id.starts_with(game))
                };
                Some((game, files.iter().find(is_it)?.clone()))
            })
            .collect();
        assert_eq!(discs.len(), GAMES.len());
        let folder = std::env::var_os("SKYLAUNCHER_PICTURES")
            .map_or_else(|| dir.path().join("figures"), PathBuf::from);
        let models = FigureModels::default();
        let last = Mutex::new(BTreeMap::new());
        let start = std::time::Instant::now();
        models
            .make(
                &discs,
                &path("SKYLAUNCHER_DOLPHIN"),
                &folder,
                &dir.path().join("t"),
                files::free_space(dir.path()),
                || {
                    if let Some(Progress { game, done, total }) = lock(&models.0).clone() {
                        let mut last = lock(&last);
                        let most: &mut (usize, usize) = last.entry(game).or_default();
                        *most = (*most).max((done, total));
                    }
                },
            )
            .unwrap();
        let status = models.status(&folder, &GAMES);
        println!("{:?} in {:.1?}", lock(&last), start.elapsed());
        println!(
            "{} pictures: {}",
            status.pictures.len(),
            status.pictures.join(" ")
        );
        assert!(status.games.iter().all(|game| game.used));
        let tried: usize = lock(&last).values().map(|(_, total)| total).sum();
        assert_eq!(status.pictures.len(), tried);
        assert_eq!(status.models, status.pictures);
        for figure in crate::catalog::all() {
            assert!(status.models.contains(&figure.model), "{}", figure.name);
        }
    }
}
