mod config;
mod discovery;
mod player;
mod server;
mod tray;

use config::{Config, Server};
use discovery::Discovered;
use player::Player;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{
    AppHandle, Emitter, Manager, RunEvent, Runtime, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_positioner::{Position, WindowExt};

const MAIN: &str = "main";
const SERVER_WINDOW: &str = "server";
const DISCOVERY_WINDOW: Duration = Duration::from_millis(1500);
/// A tray click that lands within this long after the window hid on blur is
/// the same click that caused the blur, so it must not re-open the window.
const BLUR_DEBOUNCE: Duration = Duration::from_millis(300);

pub struct AppState {
    config_dir: PathBuf,
    config: Mutex<Config>,
    discovered: Mutex<Vec<Discovered>>,
    scanning: AtomicBool,
    player: Player,
    blur_hidden_at: Mutex<Option<Instant>>,
}

impl AppState {
    pub fn player(&self) -> &Player {
        &self.player
    }

    pub fn config(&self) -> Config {
        lock(&self.config).clone()
    }

    pub fn discovered(&self) -> Vec<Discovered> {
        lock(&self.discovered).clone()
    }

    pub fn is_scanning(&self) -> bool {
        self.scanning.load(Ordering::SeqCst)
    }

    /// Apply `f` to the config and persist it. Returns the updated config.
    pub fn update_config(&self, f: impl FnOnce(&mut Config)) -> Config {
        let mut config = lock(&self.config);
        f(&mut config);
        if let Err(err) = config.save(&self.config_dir) {
            log::error!("couldn't save config: {err}");
        }
        config.clone()
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn state<R: Runtime>(app: &AppHandle<R>) -> &AppState {
    app.state::<AppState>().inner()
}

// ---------------------------------------------------------------------------
// Player and server actions (called from the tray menu and commands)

pub fn start_player<R: Runtime>(app: &AppHandle<R>) {
    let st = state(app);
    if let Err(err) = st
        .player
        .start(app, &st.config(), &st.config_dir, tray::refresh)
    {
        log::error!("{err}");
    }
    tray::refresh(app);
}

pub fn stop_player<R: Runtime>(app: &AppHandle<R>) {
    state(app).player.stop();
    tray::refresh(app);
}

/// The server changed: point squeezelite and the player view at it.
fn server_changed<R: Runtime>(app: &AppHandle<R>) {
    let st = state(app);
    if st.player.is_running() {
        st.player.stop();
        start_player(app);
    }
    let _ = app.emit_to(MAIN, "player-url", player_url(&st.config()));
    tray::refresh(app);
}

pub fn select_server<R: Runtime>(app: &AppHandle<R>, server: Server) {
    let before = state(app).config().server;
    if before.as_ref() == Some(&server) {
        return;
    }
    state(app).update_config(|c| c.server = Some(server));
    server_changed(app);
}

/// Run discovery, then (with autodetect on) make sure a found server is selected.
pub fn rescan<R: Runtime>(app: &AppHandle<R>) {
    let st = state(app);
    if st.scanning.swap(true, Ordering::SeqCst) {
        return;
    }
    tray::refresh(app);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let found = discovery::discover(DISCOVERY_WINDOW).await;
        let st = state(&app);
        *lock(&st.discovered) = found.clone();
        st.scanning.store(false, Ordering::SeqCst);

        let config = st.config();
        if config.autodetect {
            let current_found = config
                .server
                .as_ref()
                .is_some_and(|s| found.iter().any(|d| &d.server == s));
            match found.first() {
                Some(first) if !current_found => select_server(&app, first.server.clone()),
                None if config.server.is_none() => open_server_window(&app),
                _ => {}
            }
        }
        tray::refresh(&app);
    });
}

pub fn player_url(config: &Config) -> Option<String> {
    let server = config.server.as_ref()?;
    Some(format!(
        "{}/now-playing?player={}&layout=mobile",
        server.material_base_url(),
        config.mac.replace(':', "%3A")
    ))
}

// ---------------------------------------------------------------------------
// Windows

fn main_window<R: Runtime>(app: &AppHandle<R>) -> Option<WebviewWindow<R>> {
    app.get_webview_window(MAIN)
}

pub fn show_main<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = main_window(app) else {
        return;
    };
    // Linux trays don't report click positions, so there may be no tray rect.
    if window
        .move_window_constrained(Position::TrayCenter)
        .is_err()
    {
        let _ = window.move_window(Position::TopRight);
    }
    let _ = window.show();
    let _ = window.set_focus();
}

pub fn toggle_main<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = main_window(app) else {
        return;
    };
    if window.is_visible().unwrap_or(false) {
        let _ = window.hide();
        return;
    }
    let recently_hidden = lock(&state(app).blur_hidden_at)
        .take()
        .is_some_and(|t| t.elapsed() < BLUR_DEBOUNCE);
    if !recently_hidden {
        show_main(app);
    }
}

pub fn open_server_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window(SERVER_WINDOW) {
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    let built =
        WebviewWindowBuilder::new(app, SERVER_WINDOW, WebviewUrl::App("server.html".into()))
            .title("Connect to Lyrion Music Server")
            .inner_size(380.0, 190.0)
            .resizable(false)
            .minimizable(false)
            .maximizable(false)
            .center()
            .focused(true)
            .build();
    match built {
        Ok(window) => {
            let _ = window.set_focus();
        }
        Err(err) => log::error!("couldn't open server window: {err}"),
    }
}

// ---------------------------------------------------------------------------
// Commands for the two local pages

#[tauri::command]
fn get_player_url(app: AppHandle) -> Option<String> {
    player_url(&state(&app).config())
}

#[tauri::command]
fn get_server(app: AppHandle) -> Option<Server> {
    state(&app).config().server
}

#[tauri::command]
async fn connect_server(app: AppHandle, host: String, port: u16) -> Result<(), String> {
    let host = host
        .trim()
        .trim_start_matches("http://")
        .trim_end_matches('/');
    if host.is_empty() {
        return Err("Enter the server's hostname or IP address.".into());
    }
    let server = Server {
        host: host.to_string(),
        port,
    };
    server::check(&server).await.map_err(|e| e.to_string())?;

    state(&app).update_config(|c| c.autodetect = false);
    select_server(&app, server);
    tray::refresh(&app);
    if let Some(window) = app.get_webview_window(SERVER_WINDOW) {
        let _ = window.close();
    }
    show_main(&app);
    Ok(())
}

// ---------------------------------------------------------------------------

/// SIGTERM/SIGINT (logout, `kill`, Ctrl+C) would otherwise end the process
/// without running destructors, orphaning squeezelite. Exit cleanly instead.
#[cfg(unix)]
fn exit_on_signal<R: Runtime>(app: AppHandle<R>) {
    use tokio::signal::unix::{signal, SignalKind};
    tauri::async_runtime::spawn(async move {
        let (Ok(mut term), Ok(mut int)) = (
            signal(SignalKind::terminate()),
            signal(SignalKind::interrupt()),
        ) else {
            log::warn!("couldn't install signal handlers");
            return;
        };
        tokio::select! {
            _ = term.recv() => log::info!("SIGTERM received, exiting"),
            _ = int.recv() => log::info!("SIGINT received, exiting"),
        }
        state(&app).player.stop();
        app.exit(0);
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        // Must be first: a second launch just shows the running instance.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main(app);
        }))
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .build(),
        )
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_positioner::init())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let config_dir = app.path().app_config_dir()?;
            let loaded = Config::load(&config_dir);
            if let Err(err) = player::seed_name_file(&config_dir, loaded.legacy_name.as_deref()) {
                log::error!("couldn't write player name file: {err}");
            }
            if let Err(err) = loaded.config.save(&config_dir) {
                log::error!("couldn't save config: {err}");
            }
            let config = loaded.config;
            app.manage(AppState {
                config_dir,
                config: Mutex::new(config.clone()),
                discovered: Mutex::default(),
                scanning: AtomicBool::new(false),
                player: Player::default(),
                blur_hidden_at: Mutex::default(),
            });

            let handle = app.handle();
            #[cfg(unix)]
            exit_on_signal(handle.clone());
            tray::create(handle)?;
            if config.start_player {
                start_player(handle);
            }
            if config.autodetect {
                rescan(handle);
            } else if config.server.is_none() {
                open_server_window(handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != MAIN {
                return;
            }
            match event {
                WindowEvent::Focused(false) => {
                    if window.is_visible().unwrap_or(false) {
                        let _ = window.hide();
                        *lock(&state(window.app_handle()).blur_hidden_at) = Some(Instant::now());
                    }
                }
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    let _ = window.hide();
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_player_url,
            get_server,
            connect_server
        ])
        .build(tauri::generate_context!())
        .expect("error while building Lyrion Minim");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            state(app).player.stop();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_url_encodes_mac() {
        let config = Config {
            mac: "02:aa:bb:cc:dd:ee".into(),
            server: Some(Server {
                host: "lms.local".into(),
                port: 9000,
            }),
            ..Config::default()
        };
        assert_eq!(
            player_url(&config).unwrap(),
            "http://lms.local:9000/Material/now-playing?player=02%3Aaa%3Abb%3Acc%3Add%3Aee&layout=mobile"
        );
        assert_eq!(player_url(&Config::default()), None);
    }
}
