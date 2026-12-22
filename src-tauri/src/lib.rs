//! TEKNAL STUDIO Y2 Updater: installs y2-rekordbox-player on an Innioasis Y2.

pub mod assemble;
pub mod commands;
pub mod error;
pub mod fetch;
pub mod flasher;
pub mod hash;
pub mod install;
pub mod manifest;
pub mod rom_zip;
pub mod splash;

pub const APP_NAME: &str = "TEKNAL STUDIO Y2 Updater";

#[tauri::command]
fn app_update_enabled(app: tauri::AppHandle) -> bool {
    updater_configured(&app)
}

fn updater_configured(app: &tauri::AppHandle) -> bool {
    cfg!(all(
        target_os = "macos",
        target_arch = "aarch64",
        not(debug_assertions)
    )) && !tauri::is_dev()
        && app
            .config()
            .plugins
            .0
            .get("updater")
            .and_then(|config| config.get("pubkey"))
            .and_then(serde_json::Value::as_str)
            .is_some_and(|key| !key.trim().is_empty())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    use std::sync::Arc;
    use tauri::menu::{MenuBuilder, MenuItemBuilder, SubmenuBuilder};
    use tauri::{Emitter, Manager, RunEvent, WindowEvent};

    /// The id of our own Quit item in the menu.
    const QUIT: &str = "quit";

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Arc::new(install::Session::new()))
        .invoke_handler(tauri::generate_handler![
            app_update_enabled,
            commands::check_logo,
            commands::install,
            commands::flash_zip,
            commands::releases,
            commands::quit_busy,
            commands::player_ready,
            commands::open_tip_page,
            commands::open_instagram,
            commands::can_quit,
            commands::quit_anyway,
        ])
        // Our own Quit item. The ready-made one ends the app at once on a
        // Mac, with no chance to ask first, and Cmd+Q goes with it.
        .setup(|app| {
            #[cfg(target_os = "macos")]
            if updater_configured(app.handle()) {
                app.handle()
                    .plugin(tauri_plugin_updater::Builder::new().build())?;
                app.handle().plugin(tauri_plugin_process::init())?;
            }

            let quit = MenuItemBuilder::with_id(QUIT, format!("Quit {APP_NAME}"))
                .accelerator("CmdOrCtrl+Q")
                .build(app)?;
            let about = SubmenuBuilder::new(app, APP_NAME)
                .about(None)
                .separator()
                .hide()
                .hide_others()
                .show_all()
                .separator()
                .item(&quit)
                .build()?;
            let window = SubmenuBuilder::new(app, "Window")
                .minimize()
                .close_window()
                .build()?;
            app.set_menu(MenuBuilder::new(app).items(&[&about, &window]).build()?)?;
            Ok(())
        })
        .on_menu_event(|app, event| {
            if event.id().as_ref() == QUIT {
                if app.state::<Arc<install::Session>>().can_quit() {
                    app.exit(0);
                } else {
                    let _ = app.emit(commands::QUIT_ASKED, ());
                }
            }
        })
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

    // The same when the last window goes. `quit_anyway` and our Quit item
    // exit with a code, which is let through. Quit from the Dock can't be
    // held back at all.
    app.run(|app, event| match event {
        RunEvent::ExitRequested {
            api, code: None, ..
        } if !app.state::<Arc<install::Session>>().can_quit() => {
            api.prevent_exit();
            let _ = app.emit(commands::QUIT_ASKED, ());
        }
        // Leaving: a flasher still waiting for a player goes too. One that
        // is writing is left to finish.
        RunEvent::Exit => {
            app.state::<Arc<install::Session>>().stop_waiting_flasher();
        }
        _ => {}
    });
}
