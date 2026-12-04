//! TEKNAL STUDIO Y2 Updater: installs y2-rekordbox-player on an Innioasis Y2.

pub mod assemble;
pub mod commands;
pub mod error;
pub mod fetch;
pub mod flasher;
pub mod hash;
pub mod install;
pub mod manifest;
pub mod splash;

pub const APP_NAME: &str = "TEKNAL STUDIO Y2 Updater";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    use std::sync::Arc;
    use tauri::{Emitter, Manager, RunEvent, WindowEvent};

    let app = tauri::Builder::default().plugin(tauri_plugin_dialog::init())
        .manage(Arc::new(install::Session::new()))
        .invoke_handler(tauri::generate_handler![
            commands::check_logo,
            commands::install,
            commands::quit_busy,
            commands::can_quit,
            commands::quit_anyway,
        ])
        // Closing the window while the player is being written: don't, ask.
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event
                && !window.state::<Arc<install::Session>>().can_quit()
            {
                api.prevent_close();
                let _ = window.emit(commands::QUIT_ASKED, ());
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    // The same for Quit from the menu or the keyboard. `quit_anyway` exits
    // with a code, which is let through.
    app.run(|app, event| {
        if let RunEvent::ExitRequested { api, code: None, .. } = event
            && !app.state::<Arc<install::Session>>().can_quit()
        {
            api.prevent_exit();
            let _ = app.emit(commands::QUIT_ASKED, ());
        }
    });
}
