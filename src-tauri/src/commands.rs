//! Commands the frontend can call.
//!
//! None of them take a path: the frontend can only ask for the copy Skylauncher found
//! or the one the user picks in the system dialog, never for an arbitrary program.

use std::{path::PathBuf, process::Command};

use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

use crate::{
    dolphin::{self, DolphinStatus, Platform, SearchLocations},
    settings::Settings,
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

fn save_dolphin(app: &AppHandle, path: PathBuf) -> Result<DolphinStatus, String> {
    let config_dir = config_dir(app)?;
    let mut settings = Settings::load(&config_dir);
    settings.dolphin_path = Some(path.clone());
    settings
        .save(&config_dir)
        .map_err(|error| format!("Your choice couldn't be saved: {error}"))?;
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

#[tauri::command(async)]
pub fn launch_dolphin(app: AppHandle) -> Result<(), String> {
    let status = current_status(&app)?;
    let path = status
        .usable_path()
        .ok_or("Dolphin couldn't be found. Choose where it is first.")?;
    dolphin::launch(path, Platform::current())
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
