mod config;
mod discovery;
mod player;
mod server;
mod tray;
pub mod updater;
mod window;

use config::{Config, Server};
use discovery::Discovered;
use player::Player;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, RunEvent, Runtime, WebviewUrl, WebviewWindowBuilder};
use window::MAIN;

pub use updater::Status as UpdateStatus;
pub use window::show as show_main;
pub use window::toggle as toggle_main;

const SERVER_WINDOW: &str = "server";
const ABOUT_WINDOW: &str = "about";
const REPO_URL: &str = "https://github.com/longshadowdev/lyrion-minim";
const DISCOVERY_WINDOW: Duration = Duration::from_millis(1500);

pub struct AppState {
    config_dir: PathBuf,
    config: Mutex<Config>,
    discovered: Mutex<Vec<Discovered>>,
    scanning: AtomicBool,
    player: Player,
    blur_hidden_at: Mutex<Option<Instant>>,
    /// Where the tray icon is, from the last tray event (physical pixels).
    tray_rect: Mutex<Option<window::Rect>>,
    update: Mutex<Option<tauri_plugin_updater::Update>>,
    update_status: Mutex<updater::Status>,
    /// A check or install is in progress.
    update_busy: AtomicBool,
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

    pub fn update_status(&self) -> updater::Status {
        lock(&self.update_status).clone()
    }

    pub fn is_scanning(&self) -> bool {
        self.scanning.load(Ordering::SeqCst)
    }

    /// Apply `f` to the config and persist it. Returns the updated config.
    pub fn update_config(&self, f: impl FnOnce(&mut Config)) -> Config {
        let config = self.update_config_quiet(f);
        self.save_config();
        config
    }

    /// Apply `f` to the in-memory config only, for high-frequency updates
    /// (window moves/resizes). Persisted later by `save_config`.
    pub fn update_config_quiet(&self, f: impl FnOnce(&mut Config)) -> Config {
        let mut config = lock(&self.config);
        f(&mut config);
        config.clone()
    }

    pub fn save_config(&self) {
        if let Err(err) = lock(&self.config).save(&self.config_dir) {
            log::error!("couldn't save config: {err}");
        }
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

pub fn open_server_window<R: Runtime>(app: &AppHandle<R>) {
    open_dialog(
        app,
        SERVER_WINDOW,
        "server.html",
        "Connect to Lyrion Music Server",
        (380.0, 190.0),
    );
}

pub fn open_about_window<R: Runtime>(app: &AppHandle<R>) {
    open_dialog(
        app,
        ABOUT_WINDOW,
        "about.html",
        "About Lyrion Minim",
        (360.0, 340.0),
    );
}

/// Show a small fixed-size window for one of the local pages, or focus it if
/// it's already open.
pub(crate) fn open_dialog<R: Runtime>(
    app: &AppHandle<R>,
    label: &str,
    page: &str,
    title: &str,
    (width, height): (f64, f64),
) {
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    let built = WebviewWindowBuilder::new(app, label, WebviewUrl::App(page.into()))
        .title(title)
        .inner_size(width, height)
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
        Err(err) => log::error!("couldn't open {label} window: {err}"),
    }
}

// ---------------------------------------------------------------------------
// Commands for the local pages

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

#[derive(serde::Serialize)]
struct About {
    version: String,
}

#[tauri::command]
fn get_about(app: AppHandle) -> About {
    About {
        version: app.package_info().version.to_string(),
    }
}

/// Open one of a fixed set of links in the browser. The pages name a link
/// rather than pass a URL, so they can't be used to open anything else.
#[tauri::command]
fn open_link(app: AppHandle, link: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let version = app.package_info().version.to_string();
    let url = match link.as_str() {
        "repo" => REPO_URL.to_string(),
        "release" => format!("{REPO_URL}/releases/tag/app-v{version}"),
        "releases" => format!("{REPO_URL}/releases"),
        "issues" => format!("{REPO_URL}/issues"),
        "license" => format!("{REPO_URL}/blob/main/LICENSE"),
        "lyrion" => "https://lyrion.org".to_string(),
        "material" => "https://github.com/CDrummond/lms-material".to_string(),
        "squeezelite" => "https://github.com/ralph-irving/squeezelite".to_string(),
        "tauri" => "https://tauri.app".to_string(),
        _ => return Err(format!("unknown link {link}")),
    };
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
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
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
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
                tray_rect: Mutex::default(),
                update: Mutex::default(),
                update_status: Mutex::default(),
                update_busy: AtomicBool::new(false),
            });

            let handle = app.handle();
            #[cfg(unix)]
            exit_on_signal(handle.clone());
            tray::create(handle)?;
            window::apply(handle);
            if config.start_player {
                start_player(handle);
            }
            if config.autodetect {
                rescan(handle);
            } else if config.server.is_none() {
                open_server_window(handle);
            }
            updater::start_background_checks(handle);
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == MAIN {
                window::on_event(window, event);
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_player_url,
            get_server,
            connect_server,
            get_about,
            open_link,
            updater::get_update,
            updater::install_update,
            window::get_appearance
        ])
        .build(tauri::generate_context!())
        .expect("error while building Lyrion Minim");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            state(app).player.stop();
            state(app).save_config();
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
