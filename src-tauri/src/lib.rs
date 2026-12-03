//! TEKNAL STUDIO Y2 Updater: installs y2-rekordbox-player on an Innioasis Y2.

pub const APP_NAME: &str = "TEKNAL STUDIO Y2 Updater";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
