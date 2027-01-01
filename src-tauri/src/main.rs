// Don't open a console window alongside the app in Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod catalog;
mod commands;
mod companion;
mod covers;
mod disc;
mod dolphin;
mod dolphin_tool;
mod driver;
mod figures;
mod files;
mod games;
mod ini;
mod library;
mod lzma;
mod models;
mod pictures;
mod portal;
#[cfg(windows)]
mod processes;
mod qr;
mod settings;
#[cfg(test)]
mod test_support;
mod user_folder;
#[cfg(windows)]
mod windows;

use std::sync::{Mutex, MutexGuard};

use tauri::{Manager, RunEvent};

/// Locks a mutex even if another thread panicked while holding it. Everything the app
/// locks is still usable then, and the portal should keep working.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(dolphin::GameLauncher::default())
        .manage(portal::PortalService::default())
        .manage(driver::DriverChange::default())
        .manage(figures::KnownFigures::default())
        .manage(pictures::FigurePictures::default())
        .manage(models::FigureModels::default())
        .manage(companion::Companion::default())
        .register_asynchronous_uri_scheme_protocol("figures", commands::serve_figure_model)
        .invoke_handler(tauri::generate_handler![
            commands::dolphin_status,
            commands::use_detected_dolphin,
            commands::choose_dolphin,
            commands::open_dolphin,
            commands::play_game,
            commands::play_uses_portal,
            commands::set_play_uses_portal,
            commands::running_dolphin,
            commands::open_dolphin_download_page,
            commands::driver_status,
            commands::install_driver,
            commands::remove_driver,
            commands::restart_computer,
            commands::portal_state,
            commands::plug_in_portal,
            commands::unplug_portal,
            commands::game_library,
            commands::own_covers,
            commands::choose_cover,
            commands::reset_cover,
            commands::portal_games,
            commands::set_portal_game,
            commands::figure_library,
            commands::figure_catalog,
            commands::create_figure,
            commands::import_figures,
            commands::delete_figure,
            commands::export_figure,
            commands::export_all_figures,
            commands::figure_pictures,
            commands::figure_models,
            commands::make_figure_models,
            commands::remove_figure_models,
            commands::choose_figures_folder,
            commands::reset_figures_folder,
            commands::place_figure,
            commands::swap_figure,
            commands::remove_figure,
            commands::companion_status,
            commands::start_companion,
            commands::stop_companion,
        ])
        .setup(|app| {
            commands::start_portal(app.handle());
            commands::clean_up_models(app.handle());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to run Skylauncher")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                app.state::<companion::Companion>().stop();
                app.state::<portal::PortalService>().disconnect();
            }
        });
}
