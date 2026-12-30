//! Thin Tauri shell: windows, tray, IPC commands. Logic lives in the workspace crates.

use std::sync::Mutex;

use tauri::Manager;
use tauri::path::BaseDirectory;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let data_dir = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let catalog = app
                .path()
                .resolve("resources/catalog.json", BaseDirectory::Resource)?;
            let (storage, sync) =
                tracker_app::open_storage(&data_dir.join("tracker.db"), &catalog)?;
            eprintln!("catalog: {sync:?}");
            app.manage(Mutex::new(storage));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
