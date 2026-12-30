//! Vỏ Tauri mỏng: cửa sổ, khay hệ thống, lệnh IPC. Logic nằm trong các crate con.

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
