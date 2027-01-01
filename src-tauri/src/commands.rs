//! Commands the frontend can call.
//!
//! None of them take a path: the frontend can only ask for the copy Skylauncher found
//! or the one the user picks in the system dialog, never for an arbitrary program.
//! Figures work the same way: they come from the folder the user picked, and the
//! frontend only knows them by an ID.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
    thread,
};

use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Emitter, Manager, Runtime, State, UriSchemeContext, UriSchemeResponder,
    WebviewWindow,
    http::{HeaderValue, Request, Response, StatusCode, header},
};
use tauri_plugin_dialog::DialogExt;

use crate::{
    catalog::{self, CatalogFigure},
    companion::{
        self, Companion, CompanionStatus, Request as CompanionRequest,
        Response as CompanionResponse,
    },
    covers::{self, OwnCovers},
    dolphin::{
        self, DolphinStatus, GameLauncher, Platform, RunningDolphin, RunningGame, SearchLocations,
    },
    driver::{self, Change, Computer, DriverChange, DriverStatus, Prompt, Step, ThisComputer},
    figures::{
        self, CreatedFigure, ExportedFigures, FigureLibrary, FiguresFolder, ImportedFigures,
        KnownFigures,
    },
    files,
    games::{self, GameSettings, PortalGame},
    library::{self, GameLibrary},
    models::{self, FigureModels, ModelStatus},
    pictures::{self, FigurePictures, Pictures},
    portal::{PortalService, PortalState},
    settings::Settings,
    user_folder::{Places, UserFolder},
};

const DOWNLOAD_PAGE: &str = "https://dolphin-emu.org/download/";

fn config_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map_err(|error| format!("The settings folder couldn't be found: {error}"))
}

fn current_status(app: &AppHandle) -> Result<DolphinStatus, String> {
    let platform = Platform::current();
    let saved = Settings::load(&config_dir(app)?).dolphin_path;
    Ok(DolphinStatus::resolve(saved, platform, || {
        let paths = app.path();
        let home = paths.home_dir().ok();
        let user_folders: Vec<PathBuf> = [
            paths.download_dir(),
            paths.desktop_dir(),
            paths.document_dir(),
        ]
        .into_iter()
        .flatten()
        .collect();
        SearchLocations::for_platform(platform, home.as_deref(), &user_folders).find(platform)
    }))
}

fn usable_dolphin(app: &AppHandle) -> Result<PathBuf, String> {
    current_status(app)?
        .usable_path()
        .map(Path::to_path_buf)
        .ok_or_else(|| "Dolphin couldn't be found. Choose where it is first.".into())
}

fn save_dolphin(app: &AppHandle, path: PathBuf) -> Result<DolphinStatus, String> {
    Settings::update(&config_dir(app)?, |settings| {
        settings.dolphin_path = Some(path.clone());
    })?;
    Ok(DolphinStatus::Ready { path })
}

#[tauri::command(async)]
pub fn dolphin_status(app: AppHandle) -> Result<DolphinStatus, String> {
    current_status(&app)
}

/// Saves the copy that detection found.
#[tauri::command(async)]
pub fn use_detected_dolphin(app: AppHandle) -> Result<DolphinStatus, String> {
    let status = current_status(&app)?;
    match status.usable_path() {
        Some(path) => save_dolphin(&app, path.to_path_buf()),
        None => Ok(status),
    }
}

/// Lets the user pick Dolphin. Returns `None` if they close the dialog.
#[tauri::command(async)]
pub fn choose_dolphin(
    app: AppHandle,
    window: WebviewWindow,
) -> Result<Option<DolphinStatus>, String> {
    let platform = Platform::current();
    let dialog = app
        .dialog()
        .file()
        .set_title("Choose Dolphin")
        .set_parent(&window);
    let dialog = match platform {
        Platform::Windows => dialog.add_filter("Dolphin.exe", &["exe"]),
        Platform::MacOs => dialog
            .add_filter("Dolphin.app", &["app"])
            .set_directory("/Applications"),
        Platform::Linux => dialog,
    };
    let Some(file) = dialog.blocking_pick_file() else {
        return Ok(None);
    };
    let path = file
        .into_path()
        .map_err(|error| format!("That file can't be used: {error}"))?;
    dolphin::validate(&path, platform).map_err(|error| error.to_string())?;
    save_dolphin(&app, path).map(Some)
}

/// What `play_game` changed while launching a game.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayResult {
    /// Updated portal game settings, if the portal was set up for this launch.
    pub portal_games: Option<Vec<PortalGame>>,
    /// Whether the portal is ready and plugged in for this launch.
    pub portal_ready: bool,
}

/// Opens Dolphin, or brings it to the front if it's already open.
#[tauri::command(async)]
pub fn open_dolphin(app: AppHandle) -> Result<(), String> {
    dolphin::open(&usable_dolphin(&app)?, Platform::current())
}

/// Launches a game directly in Dolphin. Also turns on and plugs in the Skylauncher portal if
/// its driver is ready, unless the user wants Play to leave the portal alone. Never while a
/// game is running or starting.
#[tauri::command(async)]
pub fn play_game(
    app: AppHandle,
    launcher: State<GameLauncher>,
    portal: State<PortalService>,
    id: &str,
) -> Result<PlayResult, String> {
    let (id, name) = games::game(id)?;
    let _starting = launcher.begin()?;
    let dolphin = usable_dolphin(&app)?;
    let folder = user_folder(&app, &dolphin)?;

    let with_portal = play_uses_portal(app.clone())?
        && matches!(
            driver_status(app.clone()),
            Ok(DriverStatus::Ready { .. } | DriverStatus::Locked { .. })
        );

    if let Some(running) = launcher.running_game() {
        if running != RunningGame::Skylanders(id) {
            let other = match running {
                RunningGame::Skylanders(other) => games::game(other)?.1,
                RunningGame::Other => "Another game",
            };
            return Err(format!(
                "{other} is already running in Dolphin. Close it first to play {name}."
            ));
        }
        if with_portal && !portal.is_connected() {
            portal.connect(Prompt::Allowed)?;
            set_portal_unplugged(&app, false)?;
        }
        if launcher.focus(id)? {
            return Ok(PlayResult {
                portal_games: None,
                portal_ready: false,
            });
        }
    }

    let disc = library::find_game(
        &folder.dolphin_ini(),
        dolphin.parent().unwrap_or(Path::new("")),
        id,
    )?
    .ok_or_else(|| format!("{name} isn't in Dolphin's game folders."))?;

    let portal_games = if with_portal {
        portal.connect(Prompt::Allowed)?;
        set_portal_unplugged(&app, false)?;
        let settings = GameSettings::open(folder)?;
        settings.set(id, true)?;
        Some(settings.games()?)
    } else {
        None
    };

    launcher.launch(&dolphin, id, &disc, Platform::current())?;
    Ok(PlayResult {
        portal_games,
        portal_ready: with_portal,
    })
}

/// Whether Play gets the portal ready too.
#[tauri::command(async)]
pub fn play_uses_portal(app: AppHandle) -> Result<bool, String> {
    Ok(!Settings::load(&config_dir(&app)?).play_without_portal)
}

#[tauri::command(async)]
pub fn set_play_uses_portal(app: AppHandle, uses_portal: bool) -> Result<(), String> {
    Settings::update(&config_dir(&app)?, |settings| {
        settings.play_without_portal = !uses_portal;
    })
}

#[tauri::command(async)]
pub fn running_dolphin(launcher: State<GameLauncher>) -> RunningDolphin {
    launcher.running()
}

#[tauri::command(async)]
pub fn open_dolphin_download_page() -> Result<(), String> {
    let mut command = match Platform::current() {
        Platform::Windows => {
            let mut command = Command::new("rundll32");
            command.arg("url.dll,FileProtocolHandler");
            command
        }
        Platform::MacOs => Command::new("open"),
        Platform::Linux => Command::new("xdg-open"),
    };
    match command.arg(DOWNLOAD_PAGE).status() {
        Ok(status) if status.success() => Ok(()),
        _ => Err(format!(
            "Your browser couldn't be opened. Go to {DOWNLOAD_PAGE} to get Dolphin."
        )),
    }
}

/// Keeps the frontend up to date on the portal, and plugs it in if it's set up. A locked
/// driver waits for the user, so that starting Skylauncher never causes a prompt.
pub fn start_portal(app: &AppHandle) {
    let watched = app.clone();
    thread::spawn(move || {
        watched.state::<PortalService>().watch(|state| {
            watched.state::<Companion>().publish(&state);
            let _ = watched.emit("portal-changed", state);
        });
    });
    // Phones show the figures too, and only hear of the portal's changes otherwise.
    let watched = app.clone();
    app.state::<KnownFigures>()
        .watch(move || watched.state::<Companion>().announce("figures"));
    let app = app.clone();
    thread::spawn(move || {
        let wanted = config_dir(&app).is_ok_and(|dir| !Settings::load(&dir).portal_unplugged);
        if wanted && matches!(driver_status(app.clone()), Ok(DriverStatus::Ready { .. })) {
            let _ = app.state::<PortalService>().connect(Prompt::Never);
        }
    });
}

fn this_computer(app: &AppHandle) -> Result<ThisComputer, String> {
    let downloads = app
        .path()
        .app_cache_dir()
        .map_err(|error| format!("The downloads folder couldn't be found: {error}"))?
        .join("driver");
    Ok(ThisComputer { downloads })
}

#[tauri::command(async)]
pub fn driver_status(app: AppHandle) -> Result<DriverStatus, String> {
    if let Some(changing) = app.state::<DriverChange>().status() {
        return Ok(changing);
    }
    let settings = Settings::load(&config_dir(&app)?);
    Ok(driver::status(
        &this_computer(&app)?,
        settings.driver_restart.as_ref(),
        settings.own_driver,
    ))
}

/// Downloads and installs the driver. Progress is sent as `driver-changed` events.
#[tauri::command(async)]
pub fn install_driver(app: AppHandle) -> Result<(), String> {
    change_driver(&app, Change::Install)
}

#[tauri::command(async)]
pub fn remove_driver(app: AppHandle) -> Result<(), String> {
    let portal = app.state::<PortalService>();
    let was_connected = portal.is_connected();
    portal.disconnect();
    let result = change_driver(&app, Change::Remove);
    if result.is_err() && was_connected {
        let _ = portal.connect(Prompt::Never);
    }
    result
}

fn change_driver(app: &AppHandle, change: Change) -> Result<(), String> {
    let computer = this_computer(app)?;
    let notify = || {
        if let Ok(status) = driver_status(app.clone()) {
            let _ = app.emit("driver-changed", status);
        }
    };
    let first_step = match change {
        Change::Install => Step::Downloading,
        Change::Remove => Step::Approval,
    };
    let result = app
        .state::<DriverChange>()
        .run(change, first_step, notify, |report| {
            let pending = match change {
                Change::Install => driver::install(&computer, report),
                Change::Remove => {
                    let own = Settings::load(&config_dir(app)?).own_driver;
                    driver::remove(&computer, own, report)
                }
            }?;
            // What's there now is Skylauncher's own, or nothing after a removal.
            let own = computer.installed().map(|driver| driver.recorded_at);
            Settings::update(&config_dir(app)?, |settings| {
                settings.driver_restart = Some(pending);
                settings.own_driver = own;
            })
        });
    notify();
    result
}

#[tauri::command(async)]
pub fn restart_computer(app: AppHandle) -> Result<(), String> {
    match driver_status(app)? {
        DriverStatus::RestartNeeded { .. } => driver::restart(),
        _ => Err("Your PC doesn't need a restart.".into()),
    }
}

#[tauri::command]
pub fn portal_state(portal: State<PortalService>) -> PortalState {
    portal.state()
}

#[tauri::command(async)]
pub fn plug_in_portal(app: AppHandle, portal: State<PortalService>) -> Result<(), String> {
    set_portal_unplugged(&app, false)?;
    let _ = portal.connect(Prompt::Allowed);
    Ok(())
}

#[tauri::command(async)]
pub fn unplug_portal(app: AppHandle, portal: State<PortalService>) -> Result<(), String> {
    portal.disconnect();
    set_portal_unplugged(&app, true)
}

/// Remembers the user's choice for the next start.
fn set_portal_unplugged(app: &AppHandle, unplugged: bool) -> Result<(), String> {
    Settings::update(&config_dir(app)?, |settings| {
        settings.portal_unplugged = unplugged;
    })
}

/// Where this copy of Dolphin keeps its settings.
fn user_folder(app: &AppHandle, dolphin: &Path) -> Result<UserFolder, String> {
    let paths = app.path();
    Places {
        home: paths.home_dir().ok(),
        documents: paths.document_dir().ok(),
        config: paths.config_dir().ok(),
        data: paths.data_dir().ok(),
        ..Places::default()
    }
    .with_overrides()
    .user_folder(dolphin, Platform::current())
}

/// The Skylanders games, and whether each one is in Dolphin's game folders.
#[tauri::command(async)]
pub fn game_library(app: AppHandle) -> Result<GameLibrary, String> {
    let dolphin = usable_dolphin(&app)?;
    GameLibrary::look(
        &user_folder(&app, &dolphin)?.dolphin_ini(),
        dolphin.parent().unwrap_or(Path::new("")),
    )
}

fn covers(app: &AppHandle) -> Result<OwnCovers, String> {
    Ok(OwnCovers(config_dir(app)?.join("covers")))
}

/// The covers that the user chose, by game ID.
#[tauri::command(async)]
pub fn own_covers(app: AppHandle) -> Result<HashMap<&'static str, String>, String> {
    Ok(covers(&app)?.all())
}

/// Lets the user pick their own cover. Returns `None` if they close the dialog.
#[tauri::command(async)]
pub fn choose_cover(
    app: AppHandle,
    window: WebviewWindow,
    id: &str,
) -> Result<Option<String>, String> {
    let picked = app
        .dialog()
        .file()
        .set_title("Choose a cover")
        .set_parent(&window)
        .add_filter("Pictures", &covers::EXTENSIONS)
        .blocking_pick_file();
    let Some(file) = picked else {
        return Ok(None);
    };
    let path = file
        .into_path()
        .map_err(|error| format!("That file can't be used: {error}"))?;
    covers(&app)?.choose(id, &path).map(Some)
}

#[tauri::command(async)]
pub fn reset_cover(app: AppHandle, id: &str) -> Result<(), String> {
    covers(&app)?.reset(id)
}

fn game_settings(app: &AppHandle) -> Result<GameSettings, String> {
    GameSettings::open(user_folder(app, &usable_dolphin(app)?)?)
}

/// The Skylanders games, and whether each one uses the portal.
#[tauri::command(async)]
pub fn portal_games(app: AppHandle) -> Result<Vec<PortalGame>, String> {
    game_settings(&app)?.games()
}

/// Adds the portal to a game, or removes it.
#[tauri::command(async)]
pub fn set_portal_game(
    app: AppHandle,
    id: &str,
    uses_portal: bool,
) -> Result<Vec<PortalGame>, String> {
    let settings = game_settings(&app)?;
    settings.set(id, uses_portal)?;
    settings.games()
}

fn figures_folder(app: &AppHandle) -> Result<FiguresFolder, String> {
    let config = config_dir(app)?;
    Ok(match Settings::load(&config).figures_folder {
        Some(folder) => FiguresFolder::Custom(folder),
        None => FiguresFolder::Default(config.join("collection")),
    })
}

#[tauri::command(async)]
pub fn figure_library(app: AppHandle, known: State<KnownFigures>) -> Result<FigureLibrary, String> {
    Ok(known.look(figures_folder(&app)?))
}

#[tauri::command]
pub fn figure_catalog() -> Vec<CatalogFigure> {
    catalog::all()
}

/// Creates a new figure from the built-in catalog in the user's figures folder. `model` is
/// the name of its picture.
#[tauri::command(async)]
pub fn create_figure(
    app: AppHandle,
    known: State<KnownFigures>,
    model: String,
) -> Result<CreatedFigure, String> {
    known.create(figures_folder(&app)?, &model)
}

/// Lets the user pick `.sky` files to copy into their figures folder. Returns `None` if
/// they close the dialog.
#[tauri::command(async)]
pub fn import_figures(
    app: AppHandle,
    window: WebviewWindow,
    known: State<KnownFigures>,
) -> Result<Option<ImportedFigures>, String> {
    let picked = app
        .dialog()
        .file()
        .set_title("Import figure files")
        .set_parent(&window)
        .add_filter("Figure files", &["sky"])
        .blocking_pick_files();
    let Some(files) = picked else {
        return Ok(None);
    };
    let paths: Vec<PathBuf> = files
        .into_iter()
        .map(|file| {
            file.into_path()
                .map_err(|error| format!("That file can't be used: {error}"))
        })
        .collect::<Result<_, _>>()?;
    if paths.is_empty() {
        return Ok(None);
    }
    known.import(figures_folder(&app)?, &paths).map(Some)
}

/// Permanently deletes a figure from the user's collection folder. Refuses while the
/// figure is standing on the portal so a game can't save over a deleted file.
#[tauri::command(async)]
pub fn delete_figure(
    app: AppHandle,
    portal: State<PortalService>,
    known: State<KnownFigures>,
    id: &str,
) -> Result<FigureLibrary, String> {
    let path = known.path(id)?;
    if portal.has_figure(&path) {
        return Err("Remove this figure from the portal first.".into());
    }
    known.delete(figures_folder(&app)?, &path)
}

/// Saves a copy of one figure wherever the user chooses. Returns `None` if they close the
/// dialog.
#[tauri::command(async)]
pub fn export_figure(
    app: AppHandle,
    window: WebviewWindow,
    known: State<KnownFigures>,
    id: &str,
) -> Result<Option<String>, String> {
    let source = known.path(id)?;
    let picked = app
        .dialog()
        .file()
        .set_title("Export figure")
        .set_parent(&window)
        .set_file_name(format!("{}.sky", files::stem(&source)))
        .add_filter("Figure files", &["sky"])
        .blocking_save_file();
    let Some(file) = picked else {
        return Ok(None);
    };
    let destination = file
        .into_path()
        .map_err(|error| format!("That file can't be used: {error}"))?;
    figures::export_file(&source, &destination).map(Some)
}

/// Copies every usable figure in the collection into a folder the user chooses. Returns
/// `None` if they close the dialog.
#[tauri::command(async)]
pub fn export_all_figures(
    app: AppHandle,
    window: WebviewWindow,
    known: State<KnownFigures>,
) -> Result<Option<ExportedFigures>, String> {
    let target = figures_folder(&app)?;
    let _ = known.look(target.clone());
    let picked = app
        .dialog()
        .file()
        .set_title("Export all figures")
        .set_parent(&window)
        .blocking_pick_folder();
    let Some(folder) = picked else {
        return Ok(None);
    };
    let destination = folder
        .into_path()
        .map_err(|error| format!("That folder can't be used: {error}"))?;
    figures::export_all(&target, &destination).map(Some)
}

/// The characters' pictures, by the number in their figures. Empty without a copy of
/// Spyro's Adventure to get them from.
#[tauri::command(async)]
pub fn figure_pictures(
    app: AppHandle,
    pictures: State<FigurePictures>,
) -> Result<Pictures, String> {
    let dolphin = usable_dolphin(&app)?;
    let disc = library::find_game(
        &user_folder(&app, &dolphin)?.dolphin_ini(),
        dolphin.parent().unwrap_or(Path::new("")),
        pictures::GAME,
    )?;
    let Some(disc) = disc else {
        return Ok(Pictures::default());
    };
    let temporary = app
        .path()
        .app_cache_dir()
        .map_err(|error| format!("The cache folder couldn't be found: {error}"))?
        .join("pictures");
    Ok(pictures.of_disc(disc, &dolphin, &temporary))
}

/// The pictures and models of whole figures, which only exist once the user has made them.
#[tauri::command(async)]
pub fn figure_models(app: AppHandle, models: State<FigureModels>) -> Result<ModelStatus, String> {
    // Without Dolphin there are no games, but there may be pictures from before.
    let found = usable_dolphin(&app)
        .and_then(|dolphin| model_games(&app, &dolphin))
        .unwrap_or_default();
    Ok(models.status(&models_folder(&app)?, &ids(&found)))
}

/// Makes the pictures. Progress is sent as `figure-models-changed` events.
#[tauri::command(async)]
pub fn make_figure_models(app: AppHandle, models: State<FigureModels>) -> Result<(), String> {
    let dolphin = usable_dolphin(&app)?;
    let games = model_games(&app, &dolphin)?;
    let folder = models_folder(&app)?;
    let notify = || {
        let _ = app.emit(
            "figure-models-changed",
            models.status(&folder, &ids(&games)),
        );
    };
    let temporary = models_work_folder(&app)?;
    let free = files::free_space(&temporary);
    let result = models.make(&games, &dolphin, &folder, &temporary, free, notify);
    notify();
    result
}

#[tauri::command(async)]
pub fn remove_figure_models(app: AppHandle, models: State<FigureModels>) -> Result<(), String> {
    let result = models.remove(&models_folder(&app)?);
    if let Ok(status) = figure_models(app.clone(), models) {
        let _ = app.emit("figure-models-changed", status);
    }
    result
}

/// The games that pictures can be made from, by ID, with their files.
fn model_games(app: &AppHandle, dolphin: &Path) -> Result<Vec<(&'static str, PathBuf)>, String> {
    let settings = user_folder(app, dolphin)?.dolphin_ini();
    let mut games = Vec::new();
    for id in models::GAMES {
        let disc = library::find_game(&settings, dolphin.parent().unwrap_or(Path::new("")), id)?;
        games.extend(disc.map(|disc| (id, disc)));
    }
    Ok(games)
}

fn ids(games: &[(&'static str, PathBuf)]) -> Vec<&'static str> {
    games.iter().map(|(id, _)| *id).collect()
}

/// They're big and can be made again, so they don't belong with the settings.
fn models_folder<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, String> {
    app.path()
        .app_local_data_dir()
        .map(|folder| folder.join("figures"))
        .map_err(|error| format!("The pictures' folder couldn't be found: {error}"))
}

fn models_work_folder(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_cache_dir()
        .map(|folder| folder.join("models"))
        .map_err(|error| format!("The cache folder couldn't be found: {error}"))
}

/// Deletes what's left if Skylauncher was closed while it made pictures.
pub fn clean_up_models(app: &AppHandle) {
    if let Ok(folder) = models_work_folder(app) {
        thread::spawn(move || fs::remove_dir_all(folder));
    }
}

/// Answers the frontend's requests for the pictures and models, such as
/// `figures://localhost/16` and `figures://localhost/16.glb`.
pub fn serve_figure_model<R: Runtime>(
    context: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let folder = models_folder(context.app_handle());
    tauri::async_runtime::spawn_blocking(move || {
        let name = request.uri().path().trim_start_matches('/');
        let made = folder
            .ok()
            .and_then(|folder| models::made_file(&folder, name))
            .and_then(|(file, kind)| Some((fs::read(file).ok()?, kind)));
        let mut response = Response::new(Vec::new());
        // Models are fetched, which needs permission because this isn't the app's own
        // address. Only the app's window can use it.
        response.headers_mut().insert(
            header::ACCESS_CONTROL_ALLOW_ORIGIN,
            HeaderValue::from_static("*"),
        );
        match made {
            Some((file, kind)) => {
                response.headers_mut().insert(
                    header::CONTENT_TYPE,
                    HeaderValue::from_static(match kind {
                        models::Kind::Picture => "image/png",
                        models::Kind::Model => "model/gltf-binary",
                    }),
                );
                *response.body_mut() = file;
            }
            None => *response.status_mut() = StatusCode::NOT_FOUND,
        }
        responder.respond(response);
    });
}

/// Lets the user pick their figures folder. Returns `None` if they close the dialog.
#[tauri::command(async)]
pub fn choose_figures_folder(
    app: AppHandle,
    window: WebviewWindow,
    known: State<KnownFigures>,
) -> Result<Option<FigureLibrary>, String> {
    let picked = app
        .dialog()
        .file()
        .set_title("Choose your figures folder")
        .set_parent(&window)
        .blocking_pick_folder();
    let Some(folder) = picked else {
        return Ok(None);
    };
    let folder = folder
        .into_path()
        .map_err(|error| format!("That folder can't be used: {error}"))?;
    Settings::update(&config_dir(&app)?, |settings| {
        settings.figures_folder = Some(folder.clone());
    })?;
    Ok(Some(known.look(FiguresFolder::Custom(folder))))
}

/// Goes back to Skylauncher's default collection folder.
#[tauri::command(async)]
pub fn reset_figures_folder(
    app: AppHandle,
    known: State<KnownFigures>,
) -> Result<FigureLibrary, String> {
    let config = config_dir(&app)?;
    Settings::update(&config, |settings| {
        settings.figures_folder = None;
    })?;
    Ok(known.look(FiguresFolder::Default(config.join("collection"))))
}

#[tauri::command(async)]
pub fn place_figure(
    portal: State<PortalService>,
    known: State<KnownFigures>,
    id: &str,
) -> Result<(), String> {
    portal.place(&known.path(id)?)
}

#[tauri::command(async)]
pub fn swap_figure(
    portal: State<PortalService>,
    known: State<KnownFigures>,
    slot: usize,
    id: &str,
) -> Result<(), String> {
    portal.swap(slot, &known.path(id)?)
}

#[tauri::command(async)]
pub fn remove_figure(portal: State<PortalService>, slot: usize) -> Result<(), String> {
    portal.remove(slot)
}

/// The companion app's address and QR code, or `None` while it's off.
#[tauri::command]
pub fn companion_status(companion: State<Companion>) -> Option<CompanionStatus> {
    companion.status()
}

/// Lets phones on the network use the portal, from the page that the QR code leads to.
/// Changes are sent as `companion-changed` events.
#[tauri::command(async)]
pub fn start_companion(app: AppHandle, companion: State<Companion>) -> Result<(), String> {
    // For trying it without a network, or without Windows asking about its firewall.
    let host = match std::env::var("SKYLAUNCHER_COMPANION_HOST") {
        Ok(host) => host
            .parse()
            .map_err(|_| "SKYLAUNCHER_COMPANION_HOST isn't an address.")?,
        Err(_) => companion::network_address()?,
    };
    let (serving, answering, counting) = (app.clone(), app.clone(), app.clone());
    companion.start(
        host,
        move |path| companion_file(&serving, path),
        move |request| companion_answer(&answering, request),
        move |_| companion_changed(&counting),
    )?;
    companion_changed(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn stop_companion(app: AppHandle, companion: State<Companion>) {
    companion.stop();
    companion_changed(&app);
}

fn companion_changed(app: &AppHandle) {
    let _ = app.emit("companion-changed", app.state::<Companion>().status());
}

/// What a phone sends to change the portal.
#[derive(Deserialize)]
struct CompanionChange {
    slot: Option<usize>,
    id: Option<String>,
}

/// The phone's page and what it's made of, from the same files as the app's window.
fn companion_file(app: &AppHandle, path: &str) -> Option<CompanionResponse> {
    let name = match path {
        "/" => "companion.html",
        path if path.starts_with("/assets/") => path,
        _ => return None,
    };
    let file = app.asset_resolver().get(name.into())?;
    // Everything but the page has a name that changes with what's in it.
    Some(CompanionResponse::file(
        &file.mime_type,
        file.bytes,
        path != "/",
    ))
}

/// Which pictures a phone can ask for.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CompanionPictures {
    /// The names of the pictures of whole figures, and of those with a 3D model too.
    pictures: serde_json::Value,
    models: serde_json::Value,
    made_at: serde_json::Value,
    /// The characters that the game has a portrait of.
    portraits: Vec<u16>,
}

/// Answers a phone. It gets no more than the Portal screen does: figures by ID, never
/// paths, and nothing about the PC.
fn companion_answer(app: &AppHandle, request: &CompanionRequest) -> CompanionResponse {
    let portal = app.state::<PortalService>();
    let known = app.state::<KnownFigures>();
    let change = || {
        serde_json::from_slice::<CompanionChange>(&request.body)
            .map_err(|_| String::from("That request can't be read."))
    };
    let result = match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/api/state") => Ok(()),
        ("GET", "/api/figures") => {
            return match figures_folder(app).map(|folder| known.look(folder)) {
                Ok(FigureLibrary::Ready { figures, .. }) => CompanionResponse::json(&figures),
                Ok(FigureLibrary::Unavailable { .. }) => CompanionResponse::json(&[(); 0]),
                Err(error) => CompanionResponse::error(500, &error),
            };
        }
        // The game whose portal to show, if a Skylanders game is running.
        ("GET", "/api/game") => {
            let game = match app.state::<GameLauncher>().running_game() {
                Some(RunningGame::Skylanders(id)) => games::game(id).ok(),
                _ => None,
            };
            return CompanionResponse::json(
                &game.map(|(id, name)| serde_json::json!({ "id": id, "name": name })),
            );
        }
        ("GET", "/api/pictures") => {
            let mut made = figure_models(app.clone(), app.state())
                .and_then(|status| serde_json::to_value(status).map_err(|error| error.to_string()))
                .unwrap_or_default();
            let mut portraits: Vec<u16> = figure_pictures(app.clone(), app.state())
                .map(|pictures| pictures.into_keys().collect())
                .unwrap_or_default();
            portraits.sort_unstable();
            return CompanionResponse::json(&CompanionPictures {
                pictures: made["pictures"].take(),
                models: made["models"].take(),
                made_at: made["madeAt"].take(),
                portraits,
            });
        }
        ("POST", "/api/place") => change().and_then(|change| {
            let id = change.id.ok_or("That request can't be read.")?;
            portal.place(&known.path(&id)?)
        }),
        ("POST", "/api/swap") => change().and_then(|change| {
            let (Some(slot), Some(id)) = (change.slot, change.id) else {
                return Err("That request can't be read.".into());
            };
            portal.swap(slot, &known.path(&id)?)
        }),
        ("POST", "/api/remove") => change()
            .and_then(|change| portal.remove(change.slot.ok_or("That request can't be read.")?)),
        ("GET", path) => {
            return companion_picture(app, path).unwrap_or_else(CompanionResponse::not_found);
        }
        _ => return CompanionResponse::not_found(),
    };
    match result {
        Ok(()) => CompanionResponse::json(&portal.state()),
        Err(error) => CompanionResponse::error(409, &error),
    }
}

/// A picture or 3D model that the user has made, at `/made/<name>`, or a portrait from the
/// game, at `/portrait/<character>`.
fn companion_picture(app: &AppHandle, path: &str) -> Option<CompanionResponse> {
    if let Some(name) = path.strip_prefix("/made/") {
        let (file, kind) = models::made_file(&models_folder(app).ok()?, name)?;
        let kind = match kind {
            models::Kind::Picture => "image/png",
            models::Kind::Model => "model/gltf-binary",
        };
        // Its address has the time it was made.
        return Some(CompanionResponse::file(kind, fs::read(file).ok()?, true));
    }
    let character = path.strip_prefix("/portrait/")?.parse().ok()?;
    let portrait = app.state::<FigurePictures>().portrait(character)?;
    Some(CompanionResponse::file("image/png", portrait, false))
}
