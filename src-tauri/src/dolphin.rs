//! Finding, checking and starting the user's copy of Dolphin.

use std::{
    ffi::OsStr,
    fmt, fs, io,
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::{Mutex, MutexGuard, TryLockError},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use serde::Serialize;

use crate::{games::GAMES, lock};

pub const FLATPAK_ID: &str = "org.DolphinEmu.dolphin-emu";

/// How long to watch a new Dolphin process for an immediate failure.
const STARTUP_WATCH: Duration = Duration::from_millis(1500);

/// How long a running Dolphin may take to show its window, or to finish closing.
#[cfg(windows)]
const WINDOW_WAIT: Duration = Duration::from_secs(3);

/// The rules for what counts as Dolphin differ per OS. Passing the platform in,
/// instead of using `#[cfg]`, lets every platform's rules be tested on any machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Windows,
    MacOs,
    Linux,
}

impl Platform {
    pub fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::Linux
        }
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum DolphinStatus {
    /// The user has chosen this copy, and it is still there.
    Ready {
        path: PathBuf,
    },
    /// Nothing is saved yet, but this copy was found.
    Detected {
        path: PathBuf,
    },
    /// The saved copy is gone. `detected` is another copy, if there is one.
    Missing {
        saved_path: PathBuf,
        detected: Option<PathBuf>,
    },
    NotFound,
}

impl DolphinStatus {
    pub fn resolve(
        saved: Option<PathBuf>,
        platform: Platform,
        detect: impl FnOnce() -> Option<PathBuf>,
    ) -> Self {
        match saved {
            Some(path) if validate(&path, platform).is_ok() => Self::Ready { path },
            Some(saved_path) => Self::Missing {
                saved_path,
                detected: detect(),
            },
            None => detect().map_or(Self::NotFound, |path| Self::Detected { path }),
        }
    }

    /// The copy that can be started right now, whether or not it has been saved.
    pub fn usable_path(&self) -> Option<&Path> {
        match self {
            Self::Ready { path } | Self::Detected { path } => Some(path),
            Self::Missing { detected, .. } => detected.as_deref(),
            Self::NotFound => None,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum InvalidDolphin {
    DoesNotExist,
    WrongFile(Platform),
    /// Windows only: `Dolphin.exe` without the data folder it needs beside it.
    MissingSysFolder,
}

impl fmt::Display for InvalidDolphin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::DoesNotExist => "That file no longer exists. Choose Dolphin again.",
            Self::WrongFile(Platform::Windows) => {
                "That isn't Dolphin. Choose the file named Dolphin.exe."
            }
            Self::WrongFile(Platform::MacOs) => "That isn't Dolphin. Choose Dolphin.app.",
            Self::WrongFile(Platform::Linux) => {
                "That isn't Dolphin. Choose the dolphin-emu program or a Dolphin AppImage."
            }
            Self::MissingSysFolder => {
                "This copy of Dolphin is incomplete: its Sys folder is missing. Extract the whole \
                 download, then choose Dolphin.exe from the extracted folder."
            }
        })
    }
}

pub fn validate(path: &Path, platform: Platform) -> Result<(), InvalidDolphin> {
    if !path.exists() {
        return Err(InvalidDolphin::DoesNotExist);
    }
    let name = lowercase_name(path);
    let is_dolphin = match platform {
        Platform::Windows => path.is_file() && name == "dolphin.exe",
        Platform::MacOs => name.ends_with(".app") && path.join("Contents/MacOS/Dolphin").is_file(),
        // Plain `dolphin` is KDE's file manager, not the emulator.
        Platform::Linux => {
            let known_name = name.starts_with("dolphin-emu")
                || name == FLATPAK_ID.to_lowercase()
                || (name.contains("dolphin") && name.ends_with(".appimage"));
            known_name && path.is_file() && is_executable(path)
        }
    };
    if !is_dolphin {
        return Err(InvalidDolphin::WrongFile(platform));
    }
    // This also rules out KDE's file manager, which is `dolphin.exe` on Windows.
    if platform == Platform::Windows && !path.with_file_name("Sys").is_dir() {
        return Err(InvalidDolphin::MissingSysFolder);
    }
    Ok(())
}

/// Places to look for Dolphin, in order of preference.
#[derive(Debug, Default)]
pub struct SearchLocations {
    /// Exact paths to try first.
    pub files: Vec<PathBuf>,
    /// Folders that may contain an extracted `Dolphin…` folder.
    pub folders: Vec<PathBuf>,
    /// Folders where people make their own place for programs, such as `Apps` or
    /// `Emulators`. Each folder directly inside is searched like `folders`.
    pub parents: Vec<PathBuf>,
}

impl SearchLocations {
    /// `user_folders` are the user's Downloads, Desktop and similar folders.
    pub fn for_platform(platform: Platform, home: Option<&Path>, user_folders: &[PathBuf]) -> Self {
        let in_home = |relative: &str| home.map(|home| home.join(relative));
        let on_path = |name: &str| -> Vec<PathBuf> {
            std::env::var_os("PATH")
                .map(|path| std::env::split_paths(&path).map(|d| d.join(name)).collect())
                .unwrap_or_default()
        };
        let env_folder = |name: &str| std::env::var_os(name).map(PathBuf::from);

        match platform {
            Platform::Windows => {
                let local = env_folder("LOCALAPPDATA");
                let mut folders: Vec<PathBuf> = [
                    env_folder("ProgramFiles"),
                    env_folder("ProgramFiles(x86)"),
                    local.as_ref().map(|local| local.join("Programs")),
                    local,
                    in_home("scoop\\apps"),
                    Some("C:\\".into()),
                    home.map(Path::to_path_buf),
                ]
                .into_iter()
                .flatten()
                .collect();
                folders.extend_from_slice(user_folders);
                Self {
                    files: on_path("Dolphin.exe"),
                    folders,
                    parents: home
                        .map(Path::to_path_buf)
                        .into_iter()
                        .chain([PathBuf::from("C:\\")])
                        .collect(),
                }
            }
            Platform::MacOs => Self {
                files: [
                    Some("/Applications/Dolphin.app".into()),
                    in_home("Applications/Dolphin.app"),
                ]
                .into_iter()
                .flatten()
                .collect(),
                ..Self::default()
            },
            Platform::Linux => {
                let mut files = on_path("dolphin-emu");
                files.extend(
                    [
                        Some("/usr/bin/dolphin-emu".into()),
                        Some("/usr/local/bin/dolphin-emu".into()),
                        Some("/usr/games/dolphin-emu".into()),
                        Some(Path::new("/var/lib/flatpak/exports/bin").join(FLATPAK_ID)),
                        in_home(".local/share/flatpak/exports/bin").map(|d| d.join(FLATPAK_ID)),
                    ]
                    .into_iter()
                    .flatten(),
                );
                Self {
                    files,
                    ..Self::default()
                }
            }
        }
    }

    pub fn find(&self, platform: Platform) -> Option<PathBuf> {
        let is_valid = |path: &PathBuf| validate(path, platform).is_ok();
        self.files
            .iter()
            .find(|path| is_valid(path))
            .cloned()
            .or_else(|| {
                self.folders
                    .iter()
                    .flat_map(|folder| extracted_copies(folder))
                    .find(is_valid)
            })
            .or_else(|| {
                self.parents
                    .iter()
                    .flat_map(|parent| subfolders(parent))
                    .flat_map(|folder| extracted_copies(&folder))
                    .find(is_valid)
            })
    }
}

/// Possible `Dolphin.exe` paths in `Dolphin…` folders directly inside `folder`, and
/// one level deeper, because extracting often nests: `dolphin-2512-x64/Dolphin-x64`.
fn extracted_copies(folder: &Path) -> Vec<PathBuf> {
    dolphin_folders(folder)
        .into_iter()
        .flat_map(|outer| {
            let inner = dolphin_folders(&outer);
            // Scoop links the installed version as `current`.
            let scoop = outer.join("current");
            [outer].into_iter().chain(inner).chain([scoop])
        })
        .map(|folder| folder.join("Dolphin.exe"))
        .collect()
}

fn dolphin_folders(parent: &Path) -> Vec<PathBuf> {
    let mut folders = subfolders(parent);
    folders.retain(|path| lowercase_name(path).starts_with("dolphin"));
    // Names carry the version, so this puts newer releases first.
    folders.sort_unstable_by(|a, b| b.cmp(a));
    folders
}

fn subfolders(parent: &Path) -> Vec<PathBuf> {
    // Folders we can't read just have nothing to offer.
    let Ok(entries) = fs::read_dir(parent) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect()
}

fn lowercase_name(path: &Path) -> String {
    path.file_name()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .to_lowercase()
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .is_ok_and(|meta| meta.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(_path: &Path) -> bool {
    true
}

/// Brings this copy of Dolphin to the front if it's already open, and starts it if not.
pub fn open(path: &Path, platform: Platform) -> Result<(), String> {
    // On macOS, starting an app that's already open does this by itself. Linux has no
    // way to do it that works on every desktop.
    #[cfg(windows)]
    if let Some(window) = open_window(path, WINDOW_WAIT) {
        return bring_to_front(&window);
    }
    let mut child = spawn(command(path, None, platform))?;
    // Reap the process when Dolphin closes, so it doesn't linger as a zombie on Unix.
    thread::spawn(move || child.wait());
    Ok(())
}

/// What an open Dolphin is playing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunningGame {
    /// By its ID in `GAMES`.
    Skylanders(&'static str),
    Other,
}

/// Starts games, one at a time. It remembers the one it started, because Dolphin's window
/// only says which game it's running once that has loaded, and not at all if the user has
/// turned that off.
#[derive(Default)]
pub struct GameLauncher {
    starting: Mutex<()>,
    launched: Mutex<Option<LaunchedGame>>,
}

struct LaunchedGame {
    id: &'static str,
    #[cfg_attr(not(windows), allow(dead_code))]
    process: u32,
    /// Ends when Dolphin closes, which it does when the game ends.
    watcher: JoinHandle<()>,
}

impl GameLauncher {
    /// Keeps any other game from starting until the result is dropped.
    pub fn begin(&self) -> Result<MutexGuard<'_, ()>, String> {
        match self.starting.try_lock() {
            Ok(guard) => Ok(guard),
            Err(TryLockError::Poisoned(poisoned)) => Ok(poisoned.into_inner()),
            Err(TryLockError::WouldBlock) => Err("A game is already starting.".into()),
        }
    }

    /// Starts `disc` directly in Dolphin, closing Dolphin when the game ends.
    pub fn launch(
        &self,
        path: &Path,
        id: &'static str,
        disc: &Path,
        platform: Platform,
    ) -> Result<(), String> {
        self.start(id, command(path, Some(disc), platform))
    }

    fn start(&self, id: &'static str, command: Command) -> Result<(), String> {
        let mut child = spawn(command)?;
        let process = child.id();
        let watcher = thread::spawn(move || drop(child.wait()));
        *lock(&self.launched) = Some(LaunchedGame {
            id,
            process,
            watcher,
        });
        Ok(())
    }

    /// The game that Skylauncher started, and its process, for as long as that's open.
    fn launched(&self) -> Option<(&'static str, u32)> {
        lock(&self.launched)
            .as_ref()
            .filter(|game| !game.watcher.is_finished())
            .map(|game| (game.id, game.process))
    }

    /// The game that any copy of Dolphin is running, however it was opened.
    pub fn running_game(&self) -> Option<RunningGame> {
        game_in_windows(&all_copies())
            .or_else(|| self.launched().map(|(id, _)| RunningGame::Skylanders(id)))
    }

    /// Looks at every copy of Dolphin, however it was opened.
    pub fn running(&self) -> RunningDolphin {
        let copies = all_copies();
        let launched = self.launched().map(|(id, _)| id);
        RunningDolphin {
            open: !copies.is_empty() || launched.is_some(),
            game: match game_in_windows(&copies) {
                Some(RunningGame::Skylanders(id)) => Some(id),
                _ => launched,
            },
        }
    }

    /// Brings the Dolphin that's running the game to the front. Returns `Ok(false)` if it
    /// has closed.
    pub fn focus(&self, id: &str) -> Result<bool, String> {
        #[cfg(windows)]
        {
            let deadline = Instant::now() + WINDOW_WAIT;
            loop {
                let process = self
                    .launched()
                    .filter(|(launched, _)| *launched == id)
                    .map(|(_, process)| process);
                let window = crate::windows::find_by_title(&all_copies(), |title| {
                    game_in_title(title) == Some(id)
                })
                .or_else(|| crate::windows::frontmost(&[process?]));
                if let Some(window) = window {
                    return bring_to_front(&window).map(|()| true);
                }
                if process.is_none() {
                    return Ok(false);
                }
                if Instant::now() >= deadline {
                    return Err(
                        "Dolphin is still opening or closing this game. Try again in a moment."
                            .into(),
                    );
                }
                thread::sleep(Duration::from_millis(50));
            }
        }
        #[cfg(not(windows))]
        match self.launched() {
            Some((launched, _)) if launched == id => {
                Err("This game is already open in Dolphin.".into())
            }
            _ => Ok(false),
        }
    }
}

#[cfg(windows)]
fn bring_to_front(window: &crate::windows::Window) -> Result<(), String> {
    if window.bring_to_front() {
        Ok(())
    } else {
        Err(
            "Dolphin is already open, but Windows didn't let Skylauncher bring it to \
             the front. Choose it on the taskbar."
                .into(),
        )
    }
}

/// The window of this copy of Dolphin, or `None` if it isn't open. A copy that has no
/// window yet is starting, and one that has none any more is closing, so this waits to see.
#[cfg(windows)]
fn open_window(path: &Path, wait: Duration) -> Option<crate::windows::Window> {
    let deadline = Instant::now() + wait;
    loop {
        let ids = running_copies(path);
        if ids.is_empty() {
            return None;
        }
        let window = crate::windows::frontmost(&ids);
        if window.is_some() || Instant::now() >= deadline {
            return window;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

/// The process IDs of this copy. Other copies have their own settings, and KDE's file
/// manager has the same file name.
#[cfg(windows)]
fn running_copies(path: &Path) -> Vec<u32> {
    let (Some(name), Ok(path)) = (path.file_name(), path.canonicalize()) else {
        return Vec::new();
    };
    let is_this_copy = |id| {
        crate::processes::path(id)
            .and_then(|running| running.canonicalize())
            .is_ok_and(|running| running == path)
    };
    crate::processes::running()
        .unwrap_or_default()
        .into_iter()
        .filter(|it| name.eq_ignore_ascii_case(&it.name) && is_this_copy(it.id))
        .map(|it| it.id)
        .collect()
}

/// Builds the command that opens Dolphin, optionally booting straight into `game`.
fn command(path: &Path, game: Option<&Path>, platform: Platform) -> Command {
    let mut command = if platform == Platform::MacOs {
        let mut open = Command::new("open");
        if let Some(game) = game {
            // `-n` starts a fresh copy so macOS passes `--args` even if Dolphin is open.
            open.arg("-n")
                .arg(path)
                .args(["--args", "-b", "-e"])
                .arg(game);
        } else {
            open.arg(path);
        }
        open
    } else {
        let mut dolphin = Command::new(path);
        if let Some(game) = game {
            dolphin.args(["-b", "-e"]).arg(game);
        }
        dolphin
    };
    if let (Platform::Windows, Some(folder)) = (platform, path.parent()) {
        command.current_dir(folder);
    }
    command
}

/// Starts Dolphin and leaves it running. The caller has to wait for it to end. Fails if it can't start, or if it exits with
/// an error straight away, which is how a missing system library shows up.
fn spawn(mut command: Command) -> Result<Child, String> {
    let mut child = command
        .spawn()
        .map_err(|error| format!("Dolphin couldn't be opened: {error}"))?;
    watch_startup(&mut child, STARTUP_WATCH)
        .map_err(|error| format!("Dolphin's status couldn't be checked: {error}"))??;
    Ok(child)
}

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct RunningDolphin {
    open: bool,
    /// The Skylanders game it's running, by its ID in `GAMES`.
    game: Option<&'static str>,
}

/// The process IDs of every copy. Nothing can look for them on other systems yet.
fn all_copies() -> Vec<u32> {
    #[cfg(windows)]
    {
        crate::processes::running()
            .unwrap_or_default()
            .into_iter()
            .filter(|it| it.name.eq_ignore_ascii_case("Dolphin.exe"))
            .map(|it| it.id)
            .collect()
    }
    #[cfg(not(windows))]
    Vec::new()
}

/// The game that the windows of these processes name, with Skylanders games first.
fn game_in_windows(processes: &[u32]) -> Option<RunningGame> {
    #[cfg(windows)]
    {
        crate::windows::find_title(processes, game_in_title)
            .map(RunningGame::Skylanders)
            .or_else(|| {
                crate::windows::find_title(processes, id_in_title).map(|_| RunningGame::Other)
            })
    }
    #[cfg(not(windows))]
    {
        let _ = processes;
        None
    }
}

/// Dolphin ends the game's window title with its name and ID, such as
/// `Dolphin 2612 | JIT64 SC | … | Skylanders: Spyro's Adventure (SSPE52)`. Users can turn
/// that off, and then there's no telling.
#[cfg_attr(not(windows), allow(dead_code))]
fn game_in_title(title: &str) -> Option<&'static str> {
    let id = id_in_title(title)?;
    GAMES
        .into_iter()
        .map(|(known, _)| known)
        .find(|known| id.starts_with(known))
}

/// The ID of any game: three letters for the game, one for the region and two for the
/// publisher. KDE's file manager has the same file name, but not this kind of title.
#[cfg_attr(not(windows), allow(dead_code))]
fn id_in_title(title: &str) -> Option<String> {
    let (start, id) = title.trim_end().strip_suffix(')')?.rsplit_once('(')?;
    let is_id = id.len() == 6
        && id
            .bytes()
            .all(|it| it.is_ascii_uppercase() || it.is_ascii_digit());
    (start.starts_with("Dolphin") && is_id).then(|| id.into())
}

fn watch_startup(child: &mut Child, watch_for: Duration) -> io::Result<Result<(), String>> {
    let deadline = Instant::now() + watch_for;
    while Instant::now() < deadline {
        if let Some(status) = child.try_wait()? {
            return Ok(if status.success() {
                Ok(())
            } else {
                Err(format!(
                    "Dolphin closed as soon as it opened ({status}). Try opening it outside \
                     Skylauncher to see what it reports."
                ))
            });
        }
        thread::sleep(Duration::from_millis(50));
    }
    Ok(Ok(()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    #[test]
    fn finds_the_game_in_a_window_title() {
        for (title, game) in [
            (
                "Dolphin 2612 | JIT64 SC | Direct3D 11 | HLE | Skylanders: Spyro's Adventure (SSPE52)",
                Some("SSP"),
            ),
            ("Dolphin 2412 | Skylanders Trap Team (SK8P52)", Some("SK8")),
            (
                "Dolphin 2612 | JIT64 SC | Direct3D 11 | HLE | Wii Sports (RSPE01)",
                None,
            ),
            // While nothing runs, and with the game's name turned off.
            ("Dolphin 2612", None),
            ("Dolphin 2612 | JIT64 SC | Direct3D 11 | HLE", None),
            ("Skylanders (SSP)", None),
            ("SSPE52", None),
            ("(ééé)", None),
            ("", None),
        ] {
            assert_eq!(game_in_title(title), game, "{title}");
        }
    }

    #[test]
    fn finds_other_games_in_a_window_title() {
        for (title, is_game) in [
            (
                "Dolphin 2612 | JIT64 SC | Direct3D 11 | HLE | Wii Sports (RSPE01)",
                true,
            ),
            ("Dolphin 2612", false),
            ("Dolphin 2612 | JIT64 SC | Direct3D 11 | HLE", false),
            ("Photos (BACKUP)", false),
            ("Dolphin 2612 (folder)", false),
        ] {
            assert_eq!(id_in_title(title).is_some(), is_game, "{title}");
        }
    }

    /// A program that runs for about as many seconds.
    fn runs_for(seconds: u32) -> Command {
        let mut command;
        if cfg!(windows) {
            command = Command::new("ping");
            command.args(["-n", &(seconds + 1).to_string(), "127.0.0.1"]);
        } else {
            command = Command::new("sleep");
            command.arg(seconds.to_string());
        }
        command.stdout(std::process::Stdio::null());
        command
    }

    #[test]
    fn a_launched_game_counts_as_running_until_it_closes() {
        let launcher = GameLauncher::default();
        assert_eq!(launcher.launched(), None);

        launcher.start("SSP", runs_for(4)).unwrap();
        assert_eq!(launcher.launched().map(|(id, _)| id), Some("SSP"));
        assert!(launcher.running().open);

        let deadline = Instant::now() + Duration::from_secs(20);
        while launcher.launched().is_some() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(launcher.launched(), None);
        assert_eq!(launcher.focus("SSP"), Ok(false));
    }

    #[test]
    fn only_one_game_starts_at_a_time() {
        let launcher = GameLauncher::default();
        let first = launcher.begin().unwrap();
        assert!(launcher.begin().is_err());
        drop(first);
        assert!(launcher.begin().is_ok());
    }

    fn extract_windows_copy(folder: PathBuf) -> PathBuf {
        fs::create_dir_all(folder.join("Sys")).unwrap();
        let exe = folder.join("Dolphin.exe");
        fs::write(&exe, "").unwrap();
        exe
    }

    fn write_program(path: PathBuf) -> PathBuf {
        fs::write(&path, "").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        path
    }

    #[test]
    fn windows_accepts_a_complete_copy() {
        let dir = TempDir::new();
        let exe = extract_windows_copy(dir.path().join("Dolphin-x64"));
        assert_eq!(validate(&exe, Platform::Windows), Ok(()));
    }

    #[test]
    fn windows_rejects_a_copy_without_its_sys_folder() {
        let dir = TempDir::new();
        let exe = dir.path().join("Dolphin.exe");
        fs::write(&exe, "").unwrap();
        assert_eq!(
            validate(&exe, Platform::Windows),
            Err(InvalidDolphin::MissingSysFolder)
        );
    }

    #[test]
    fn windows_rejects_other_programs_in_the_dolphin_folder() {
        let dir = TempDir::new();
        extract_windows_copy(dir.path().to_path_buf());
        let tool = dir.path().join("DolphinTool.exe");
        fs::write(&tool, "").unwrap();
        assert_eq!(
            validate(&tool, Platform::Windows),
            Err(InvalidDolphin::WrongFile(Platform::Windows))
        );
    }

    #[test]
    fn a_deleted_file_is_reported_as_gone() {
        let dir = TempDir::new();
        assert_eq!(
            validate(&dir.path().join("Dolphin.exe"), Platform::Windows),
            Err(InvalidDolphin::DoesNotExist)
        );
    }

    #[test]
    fn macos_accepts_only_the_dolphin_app() {
        let dir = TempDir::new();
        let app = dir.path().join("Dolphin.app");
        fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        assert!(validate(&app, Platform::MacOs).is_err());
        fs::write(app.join("Contents/MacOS/Dolphin"), "").unwrap();
        assert_eq!(validate(&app, Platform::MacOs), Ok(()));
    }

    #[test]
    fn linux_accepts_packages_flatpaks_and_appimages() {
        let dir = TempDir::new();
        for name in [
            "dolphin-emu",
            FLATPAK_ID,
            "Dolphin_Emulator-x86_64.AppImage",
        ] {
            let program = write_program(dir.path().join(name));
            assert_eq!(validate(&program, Platform::Linux), Ok(()), "{name}");
        }
    }

    #[test]
    fn linux_rejects_the_kde_file_manager() {
        let dir = TempDir::new();
        let program = write_program(dir.path().join("dolphin"));
        assert_eq!(
            validate(&program, Platform::Linux),
            Err(InvalidDolphin::WrongFile(Platform::Linux))
        );
    }

    fn search_folder(folder: &Path) -> Option<PathBuf> {
        SearchLocations {
            folders: vec![folder.to_path_buf()],
            ..Default::default()
        }
        .find(Platform::Windows)
    }

    #[test]
    fn finds_a_nested_extracted_copy() {
        let dir = TempDir::new();
        let exe = extract_windows_copy(dir.path().join("dolphin-2512-x64").join("Dolphin-x64"));
        assert_eq!(search_folder(dir.path()), Some(exe));
    }

    #[test]
    fn finds_a_scoop_install() {
        let dir = TempDir::new();
        let exe = extract_windows_copy(dir.path().join("dolphin").join("current"));
        assert_eq!(search_folder(dir.path()), Some(exe));
    }

    #[test]
    fn finds_a_copy_in_a_folder_the_user_made_for_programs() {
        let home = TempDir::new();
        let exe = extract_windows_copy(home.path().join("Apps").join("Dolphin-x64"));
        let locations = SearchLocations::for_platform(Platform::Windows, Some(home.path()), &[]);
        let only_home = SearchLocations {
            parents: locations.parents.into_iter().take(1).collect(),
            ..Default::default()
        };
        assert_eq!(only_home.find(Platform::Windows), Some(exe));
    }

    #[test]
    fn prefers_the_newer_release_and_skips_incomplete_copies() {
        let dir = TempDir::new();
        extract_windows_copy(dir.path().join("dolphin-2409-x64"));
        let newer = extract_windows_copy(dir.path().join("dolphin-2512-x64"));
        let incomplete = dir.path().join("dolphin-2603-x64");
        fs::create_dir(&incomplete).unwrap();
        fs::write(incomplete.join("Dolphin.exe"), "").unwrap();
        assert_eq!(search_folder(dir.path()), Some(newer));
    }

    #[test]
    fn prefers_exact_files_over_folders() {
        let dir = TempDir::new();
        let on_path = extract_windows_copy(dir.path().join("tools"));
        extract_windows_copy(dir.path().join("Dolphin-x64"));
        let locations = SearchLocations {
            files: vec![on_path.clone()],
            folders: vec![dir.path().to_path_buf()],
            ..Default::default()
        };
        assert_eq!(locations.find(Platform::Windows), Some(on_path));
    }

    #[test]
    fn finds_nothing_in_missing_or_unrelated_folders() {
        let dir = TempDir::new();
        extract_windows_copy(dir.path().join("Other"));
        assert_eq!(search_folder(dir.path()), None);
        assert_eq!(search_folder(&dir.path().join("nope")), None);
    }

    #[test]
    fn status_covers_saved_moved_detected_and_absent_copies() {
        let dir = TempDir::new();
        let saved = extract_windows_copy(dir.path().join("saved"));
        let other = extract_windows_copy(dir.path().join("other"));
        let gone = dir.path().join("gone").join("Dolphin.exe");
        let resolve = |saved: Option<&PathBuf>, detected: Option<&PathBuf>| {
            DolphinStatus::resolve(saved.cloned(), Platform::Windows, || detected.cloned())
        };

        assert_eq!(
            resolve(Some(&saved), Some(&other)),
            DolphinStatus::Ready { path: saved }
        );
        assert_eq!(
            resolve(Some(&gone), Some(&other)),
            DolphinStatus::Missing {
                saved_path: gone,
                detected: Some(other.clone())
            }
        );
        assert_eq!(
            resolve(None, Some(&other)),
            DolphinStatus::Detected { path: other }
        );
        assert_eq!(resolve(None, None), DolphinStatus::NotFound);
    }

    #[test]
    fn status_matches_the_shape_the_frontend_expects() {
        let status = DolphinStatus::Missing {
            saved_path: "old".into(),
            detected: None,
        };
        assert_eq!(
            serde_json::to_value(status).unwrap(),
            serde_json::json!({ "state": "missing", "savedPath": "old", "detected": null })
        );
    }

    fn exits_with(code: &str) -> Child {
        if cfg!(windows) {
            Command::new("cmd").args(["/C", "exit", code]).spawn()
        } else {
            Command::new("sh")
                .args(["-c", &format!("exit {code}")])
                .spawn()
        }
        .unwrap()
    }

    #[test]
    fn an_immediate_failure_is_reported() {
        let watch_for = Duration::from_secs(10);
        let watch = |code| watch_startup(&mut exits_with(code), watch_for).unwrap();
        assert!(watch("3").is_err());
        assert!(watch("0").is_ok());
    }

    #[cfg(windows)]
    #[test]
    fn only_the_same_copy_counts_as_running() {
        let own = std::env::current_exe().unwrap();
        assert_eq!(running_copies(&own), [std::process::id()]);

        let dir = TempDir::new();
        let other = dir.path().join(own.file_name().unwrap());
        fs::write(&other, "").unwrap();
        assert!(running_copies(&other).is_empty());
    }

    #[test]
    fn a_program_that_cannot_start_is_reported() {
        let dir = TempDir::new();
        let error = spawn(command(
            &dir.path().join("Dolphin.exe"),
            None,
            Platform::Windows,
        ))
        .unwrap_err();
        assert!(error.starts_with("Dolphin couldn't be opened"), "{error}");

        let launcher = GameLauncher::default();
        let error = launcher
            .launch(
                &dir.path().join("Dolphin.exe"),
                "SSP",
                &dir.path().join("game.wbfs"),
                Platform::Windows,
            )
            .unwrap_err();
        assert_eq!(launcher.launched(), None);
        assert!(error.starts_with("Dolphin couldn't be opened"), "{error}");
    }

    #[test]
    fn launch_commands_pass_batch_and_exec_per_platform() {
        fn args(cmd: &Command) -> Vec<&OsStr> {
            cmd.get_args().collect()
        }
        let game = Path::new("games/spyro.wbfs");

        let win = command(
            Path::new("C:/Dolphin/Dolphin.exe"),
            Some(game),
            Platform::Windows,
        );
        assert_eq!(win.get_program(), OsStr::new("C:/Dolphin/Dolphin.exe"));
        assert_eq!(
            args(&win),
            [OsStr::new("-b"), OsStr::new("-e"), game.as_os_str()]
        );
        assert_eq!(win.get_current_dir(), Some(Path::new("C:/Dolphin")));

        let mac = command(
            Path::new("/Applications/Dolphin.app"),
            Some(game),
            Platform::MacOs,
        );
        assert_eq!(mac.get_program(), OsStr::new("open"));
        assert_eq!(
            args(&mac),
            [
                OsStr::new("-n"),
                OsStr::new("/Applications/Dolphin.app"),
                OsStr::new("--args"),
                OsStr::new("-b"),
                OsStr::new("-e"),
                game.as_os_str(),
            ]
        );

        let linux = command(
            Path::new("/usr/bin/dolphin-emu"),
            Some(game),
            Platform::Linux,
        );
        assert_eq!(linux.get_program(), OsStr::new("/usr/bin/dolphin-emu"));
        assert_eq!(
            args(&linux),
            [OsStr::new("-b"), OsStr::new("-e"), game.as_os_str()]
        );
    }
}
