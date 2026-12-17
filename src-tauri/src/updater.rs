//! In-app updates from GitHub Releases, via tauri-plugin-updater.
//!
//! The release workflow publishes signed update bundles and a `latest.json`
//! manifest. The app checks it on launch and every few hours (unless turned
//! off in the tray menu), or on demand from "Check for Updates…".
//!
//! Background checks only change the tray menu, so the app never interrupts
//! with a dialog on its own. A manual check always answers with a dialog.

use crate::{lock, state, tray};
use std::sync::atomic::Ordering;
use std::time::Duration;
use tauri::{AppHandle, Runtime};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_updater::{Update, UpdaterExt};

const FIRST_CHECK_DELAY: Duration = Duration::from_secs(10);
const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
const MAX_NOTES_CHARS: usize = 600;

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

fn prompt_install<R: Runtime>(app: &AppHandle<R>, update: Update) {
    let mut text = format!(
        "Lyrion Minim {} is available. You have {}.\n\n\
         The player stops while the update installs, then the app restarts.",
        update.version, update.current_version
    );
    if let Some(notes) = update
        .body
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
    {
        text.push_str("\n\n");
        text.push_str(&truncate(notes, MAX_NOTES_CHARS));
    }
    let app2 = app.clone();
    app.dialog()
        .message(text)
        .title("Update Available")
        .kind(MessageDialogKind::Info)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Install and Restart".into(),
            "Later".into(),
        ))
        .show(move |install| {
            if install {
                tauri::async_runtime::spawn(async move { install_update(&app2, update).await });
            }
        });
}

async fn install_update<R: Runtime>(app: &AppHandle<R>, update: Update) {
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

    let result = update.download_and_install(|_, _| {}, || {}).await;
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
            message(
                app,
                MessageDialogKind::Error,
                "Update failed",
                &format!(
                    "{}\n\nYou can try again from the menu, or download it from GitHub.",
                    describe_install_error(&err)
                ),
            );
        }
    }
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
            format!("The download couldn't be verified as a genuine Lyrion Minim release, so it wasn't installed. ({err})")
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

/// Cut release notes to `max` characters at a line or word boundary.
fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let cut: String = text.chars().take(max).collect();
    let end = cut
        .rfind('\n')
        .or_else(|| cut.rfind(' '))
        .unwrap_or(cut.len());
    format!("{}…", cut[..end].trim_end())
}

#[cfg(test)]
mod tests {
    use super::truncate;

    #[test]
    fn short_notes_are_unchanged() {
        assert_eq!(truncate("Fixes", 10), "Fixes");
    }

    #[test]
    fn long_notes_cut_at_a_boundary() {
        assert_eq!(truncate("one two three four", 12), "one two…");
        assert_eq!(truncate("line one\nline two", 12), "line one…");
        assert_eq!(truncate("ééééé", 3), "ééé…");
    }
}
