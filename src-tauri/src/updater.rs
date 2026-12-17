//! In-app updates from GitHub Releases, via tauri-plugin-updater.
//!
//! The release workflow publishes signed update bundles and a `latest.json`
//! manifest. The app checks it on launch and every few hours (unless turned
//! off in the tray menu), or on demand from "Check for Updates…".
//!
//! Background checks only change the tray menu, so the app never interrupts
//! with a dialog on its own. A manual check always answers: "up to date" and
//! errors use a native message box, and an available update opens the update
//! window (ui/update.html), which shows the notes and install progress.

use crate::{lock, state, tray};
use std::sync::atomic::Ordering;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_updater::{Update, UpdaterExt};

const FIRST_CHECK_DELAY: Duration = Duration::from_secs(10);
const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
pub const UPDATE_WINDOW: &str = "update";

/// Where the updater is up to, shown in the tray menu.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Idle,
    Checking,
    /// A newer version is available (its version string).
    Available(String),
    Installing,
}

/// Start the background check loop. Each round respects the current
/// "Check for Updates Automatically" setting.
pub fn start_background_checks<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK_DELAY).await;
        loop {
            if state(&app).config().check_for_updates {
                check(&app, false).await;
            }
            tokio::time::sleep(CHECK_INTERVAL).await;
        }
    });
}

/// "Check for Updates…" from the tray menu.
pub fn check_now<R: Runtime>(app: &AppHandle<R>) {
    // An update already found: go straight to the install prompt.
    if let Some(update) = lock(&state(app).update).clone() {
        prompt_install(app, update);
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move { check(&app, true).await });
}

async fn check<R: Runtime>(app: &AppHandle<R>, interactive: bool) {
    let st = state(app);
    if st.update_busy.swap(true, Ordering::SeqCst) {
        return;
    }
    set_status(app, Status::Checking);

    let result = match app.updater() {
        Ok(updater) => updater.check().await,
        Err(err) => Err(err),
    };
    st.update_busy.store(false, Ordering::SeqCst);

    match result {
        Ok(Some(update)) => {
            log::info!("update available: {}", update.version);
            *lock(&st.update) = Some(update.clone());
            set_status(app, Status::Available(update.version.clone()));
            if interactive {
                prompt_install(app, update);
            }
        }
        Ok(None) => {
            *lock(&st.update) = None;
            set_status(app, Status::Idle);
            if interactive {
                message(
                    app,
                    MessageDialogKind::Info,
                    "You're up to date",
                    &format!(
                        "Lyrion Minim {} is the latest version.",
                        app.package_info().version
                    ),
                );
            }
        }
        Err(err) => {
            log::warn!("update check failed: {err}");
            set_status(app, Status::Idle);
            if interactive {
                message(
                    app,
                    MessageDialogKind::Error,
                    "Couldn't check for updates",
                    &format!("{err}\n\nCheck your internet connection and try again."),
                );
            }
        }
    }
}

fn prompt_install<R: Runtime>(app: &AppHandle<R>, _update: Update) {
    crate::open_dialog(
        app,
        UPDATE_WINDOW,
        "update.html",
        "Software Update",
        (440.0, 380.0),
    );
}

/// What the update window shows.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    version: String,
    current_version: String,
    /// Release notes as written (Markdown); the page renders them.
    notes: Option<String>,
    installing: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    /// Percent downloaded, when the server sends a size.
    percent: Option<u8>,
    /// The download is done and the update is being installed.
    installing: bool,
}

#[tauri::command]
pub fn get_update(app: AppHandle) -> Option<UpdateInfo> {
    let st = state(&app);
    let update = lock(&st.update).clone()?;
    Some(UpdateInfo {
        version: update.version,
        current_version: update.current_version,
        notes: update.body.filter(|n| !n.trim().is_empty()),
        installing: st.update_status() == Status::Installing,
    })
}

#[tauri::command]
pub fn install_update(app: AppHandle) -> Result<(), String> {
    let update = lock(&state(&app).update)
        .clone()
        .ok_or("No update is available.")?;
    tauri::async_runtime::spawn(async move { install(&app, update).await });
    Ok(())
}

async fn install<R: Runtime>(app: &AppHandle<R>, update: Update) {
    let st = state(app);
    if st.update_busy.swap(true, Ordering::SeqCst) {
        return;
    }
    set_status(app, Status::Installing);
    log::info!("downloading update {}", update.version);

    // On Windows the installer takes over and the process exits inside
    // `download_and_install`, so stop the player first on every platform.
    let was_running = st.player().is_running();
    st.player().stop();
    st.save_config();

    let mut downloaded: u64 = 0;
    let mut last_percent = None;
    let result = update
        .download_and_install(
            |chunk, total| {
                downloaded += chunk as u64;
                let percent = download_percent(downloaded, total);
                if percent != last_percent {
                    last_percent = percent;
                    emit_progress(
                        app,
                        Progress {
                            percent,
                            installing: false,
                        },
                    );
                }
            },
            || {
                emit_progress(
                    app,
                    Progress {
                        percent: Some(100),
                        installing: true,
                    },
                )
            },
        )
        .await;
    st.update_busy.store(false, Ordering::SeqCst);
    match result {
        Ok(()) => {
            log::info!("update installed, restarting");
            app.restart();
        }
        Err(err) => {
            log::error!("update failed: {err}");
            set_status(app, Status::Available(update.version.clone()));
            if was_running {
                crate::start_player(app);
            }
            let reason = describe_install_error(&err);
            if app.get_webview_window(UPDATE_WINDOW).is_some() {
                let _ = app.emit_to(UPDATE_WINDOW, "update-error", reason);
            } else {
                message(
                    app,
                    MessageDialogKind::Error,
                    "Update failed",
                    &format!(
                        "{reason}\n\nYou can try again from the menu, or download it from GitHub."
                    ),
                );
            }
        }
    }
}

fn emit_progress<R: Runtime>(app: &AppHandle<R>, progress: Progress) {
    let _ = app.emit_to(UPDATE_WINDOW, "update-progress", progress);
}

/// Whole percent downloaded, or `None` when the size isn't known.
fn download_percent(downloaded: u64, total: Option<u64>) -> Option<u8> {
    let total = total.filter(|t| *t > 0)?;
    Some((downloaded.min(total) * 100 / total) as u8)
}

/// Plain-language reason for a failed install. Every verification failure
/// means the same thing to the user: the download wasn't trusted.
fn describe_install_error(err: &tauri_plugin_updater::Error) -> String {
    use tauri_plugin_updater::Error as E;
    match err {
        E::Minisign(_)
        | E::Base64(_)
        | E::SignatureUtf8(_)
        | E::SignedVersionMismatch { .. }
        | E::MissingSignedVersion => {
            "The download couldn't be verified as a genuine Lyrion Minim release, so it wasn't installed.".into()
        }
        E::AuthenticationFailed => "The admin password prompt was cancelled.".into(),
        _ => err.to_string(),
    }
}

fn set_status<R: Runtime>(app: &AppHandle<R>, status: Status) {
    *lock(&state(app).update_status) = status;
    tray::refresh(app);
}

fn message<R: Runtime>(app: &AppHandle<R>, kind: MessageDialogKind, title: &str, text: &str) {
    app.dialog()
        .message(text)
        .title(title)
        .kind(kind)
        .buttons(MessageDialogButtons::Ok)
        .show(|_| {});
}

#[cfg(test)]
mod tests {
    use super::download_percent;

    #[test]
    fn percent_needs_a_total() {
        assert_eq!(download_percent(10, None), None);
        assert_eq!(download_percent(10, Some(0)), None);
    }

    #[test]
    fn percent_is_clamped() {
        assert_eq!(download_percent(0, Some(200)), Some(0));
        assert_eq!(download_percent(101, Some(200)), Some(50));
        assert_eq!(download_percent(300, Some(200)), Some(100));
    }
}
