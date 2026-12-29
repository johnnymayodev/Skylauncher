// Don't open a console window alongside the app in Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod dolphin;
mod settings;
#[cfg(test)]
mod test_support;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::dolphin_status,
            commands::use_detected_dolphin,
            commands::choose_dolphin,
            commands::launch_dolphin,
            commands::open_dolphin_download_page,
        ])
        .run(tauri::generate_context!())
        .expect("failed to run Skylauncher");
}
