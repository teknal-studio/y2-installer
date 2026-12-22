//! App updates belong to the native process, across webview reloads.

use std::sync::{Arc, Mutex};

use serde::Serialize;
#[cfg(target_os = "macos")]
use tauri::Manager;
use tauri::{AppHandle, State};

use crate::install::Session;

#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
enum Phase {
    #[default]
    Idle,
    #[cfg(target_os = "macos")]
    Checking,
    #[cfg(target_os = "macos")]
    Available,
    #[cfg(target_os = "macos")]
    Downloading,
    #[cfg(target_os = "macos")]
    Installing,
    #[cfg(target_os = "macos")]
    Restarting,
    #[cfg(target_os = "macos")]
    Reopen,
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    phase: Phase,
    version: Option<String>,
    progress: Option<u32>,
    failed: bool,
    attempt: u32,
    y2_running: bool,
}

#[derive(Default)]
struct UpdateState {
    status: Status,
    #[cfg(target_os = "macos")]
    pending: Option<tauri_plugin_updater::Update>,
}

#[derive(Default)]
pub struct AppUpdates(Mutex<UpdateState>);

#[tauri::command]
pub fn app_update_status(
    updates: State<'_, AppUpdates>,
    session: State<'_, Arc<Session>>,
) -> Status {
    let mut status = updates.0.lock().unwrap().status.clone();
    status.y2_running = session.y2_running();
    status
}

#[cfg(target_os = "macos")]
pub fn check_at_launch(app: &AppHandle) -> tauri::Result<()> {
    use std::time::Duration;
    use tauri_plugin_updater::UpdaterExt;

    if !cfg!(all(target_arch = "aarch64", not(debug_assertions)))
        || tauri::is_dev()
        || running_bundle().is_none()
        || !app
            .config()
            .plugins
            .0
            .get("updater")
            .and_then(|config| config.get("pubkey"))
            .and_then(serde_json::Value::as_str)
            .is_some_and(|key| !key.trim().is_empty())
    {
        return Ok(());
    }

    app.plugin(tauri_plugin_updater::Builder::new().build())?;
    app.state::<AppUpdates>().0.lock().unwrap().status.phase = Phase::Checking;
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let pending = async {
            app.updater_builder()
                .timeout(Duration::from_secs(10))
                .configure_client(|client| {
                    // Reset the read deadline whenever bytes arrive.
                    client
                        .connect_timeout(Duration::from_secs(10))
                        .read_timeout(Duration::from_secs(60))
                })
                .build()?
                .check()
                .await
        }
        .await
        .ok()
        .flatten()
        .filter(|update| {
            let version = update
                .version
                .split_once('+')
                .map_or(update.version.as_str(), |(v, _)| v);
            update.download_url.scheme() == "https" && !version.contains('-')
        });

        let updates = app.state::<AppUpdates>();
        let mut state = updates.0.lock().unwrap();
        if let Some(ref update) = pending {
            state.status.version = Some(update.version.clone());
            state.status.phase = Phase::Available;
        } else {
            state.status.phase = Phase::Idle;
        }
        state.pending = pending;
    });
    Ok(())
}

#[tauri::command]
pub fn start_app_update(app: AppHandle) -> Result<(), &'static str> {
    #[cfg(target_os = "macos")]
    {
        let bundle = running_bundle().ok_or("App updates require a packaged build")?;
        let session = app.state::<Arc<Session>>();
        // Acquire before taking the update or starting any asynchronous work.
        let reservation = session.reserve_app_update().ok_or("Installer is busy")?;
        let updates = app.state::<AppUpdates>();
        let mut update = {
            let mut state = updates.0.lock().unwrap();
            let update = state.pending.take().ok_or("No app update is available")?;
            state.status.attempt += 1;
            state.status.phase = Phase::Downloading;
            state.status.failed = false;
            state.status.progress = None;
            update
        };

        tauri::async_runtime::spawn(async move {
            let updates = app.state::<AppUpdates>();
            // Tauri's manifest request has a short timeout. The archive can take
            // much longer on slow connections.
            update.timeout = None;
            let result = install_update(&updates, &update).await;
            if let Err(error) = result {
                eprintln!("App update failed: {error}");
                let mut state = updates.0.lock().unwrap();
                state.pending = Some(update);
                state.status.phase = Phase::Available;
                state.status.failed = true;
                drop(reservation);
                return;
            }

            {
                let mut state = updates.0.lock().unwrap();
                state.status.phase = Phase::Restarting;
                state.status.version = None;
            }
            // Launch the updated bundle through Launch Services and check that
            // macOS accepted the request before exiting the current instance.
            if tauri::async_runtime::spawn_blocking(move || reopen_bundle(bundle))
                .await
                .unwrap_or(false)
            {
                app.exit(0);
                // Keep the session reserved until the run loop exits.
                std::future::pending::<()>().await;
            }
            let mut state = updates.0.lock().unwrap();
            state.status.phase = Phase::Reopen;
            drop(reservation);
        });
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        Err("App updates are unavailable")
    }
}

#[cfg(target_os = "macos")]
async fn install_update(
    updates: &AppUpdates,
    update: &tauri_plugin_updater::Update,
) -> tauri_plugin_updater::Result<()> {
    let mut downloaded = 0_u64;
    update
        .download_and_install(
            |chunk, total| {
                downloaded += chunk as u64;
                updates.0.lock().unwrap().status.progress = total
                    .filter(|&total| total > 0)
                    .map(|total| (downloaded.saturating_mul(100) / total).min(100) as u32);
            },
            || updates.0.lock().unwrap().status.phase = Phase::Installing,
        )
        .await
}

#[cfg(target_os = "macos")]
fn running_bundle() -> Option<std::path::PathBuf> {
    let executable = std::env::current_exe().ok()?;
    let macos = executable.parent()?;
    let contents = macos.parent()?;
    let bundle = contents.parent()?;
    if macos.file_name()? == "MacOS"
        && contents.file_name()? == "Contents"
        && bundle.extension()? == "app"
    {
        Some(bundle.to_owned())
    } else {
        None
    }
}

#[cfg(target_os = "macos")]
fn reopen_bundle(bundle: std::path::PathBuf) -> bool {
    std::process::Command::new("/usr/bin/open")
        .arg("-n")
        .arg(bundle)
        .status()
        .is_ok_and(|status| status.success())
}
