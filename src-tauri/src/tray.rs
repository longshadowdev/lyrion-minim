//! The tray icon and its native menu, which is the app's settings UI.
//!
//! The menu is rebuilt from state after every change rather than mutated in
//! place: it's small, and this keeps the menu a pure function of state.

use crate::config::{SizePreset, WindowPrefs, DEFAULT_OPACITY};
use crate::{state, window, AppState, UpdateStatus};
use tauri::image::Image;
use tauri::menu::{
    AboutMetadata, CheckMenuItem, IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem,
    Submenu,
};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Runtime};
use tauri_plugin_autostart::ManagerExt;

const TRAY: &str = "main";

pub fn create<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let mut builder = TrayIconBuilder::with_id(TRAY)
        .tooltip("Lyrion Minim")
        .menu(&build_menu(app)?)
        // Left click opens the player; right click opens the menu.
        .show_menu_on_left_click(false)
        .on_menu_event(on_menu_event)
        .on_tray_icon_event(|tray, event| {
            tauri_plugin_positioner::on_tray_event(tray.app_handle(), &event);
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                crate::toggle_main(tray.app_handle());
            }
        });
    builder = builder.icon(tray_icon());
    // A template image is drawn by macOS in the menu bar's own colour, so it
    // matches light, dark and highlighted menu bars like the system icons.
    #[cfg(target_os = "macos")]
    {
        builder = builder.icon_as_template(true);
    }
    builder.build(app)?;
    Ok(())
}

/// The tray icon for this platform, built by `icons/source/build.sh`.
fn tray_icon() -> Image<'static> {
    #[cfg(target_os = "macos")]
    let icon = tauri::include_image!("icons/tray/macos-template.png");
    #[cfg(windows)]
    let icon = tauri::include_image!("icons/tray/windows.png");
    #[cfg(not(any(target_os = "macos", windows)))]
    let icon = tauri::include_image!("icons/tray/linux.png");
    icon
}

/// Rebuild the menu to reflect current state.
pub fn refresh<R: Runtime>(app: &AppHandle<R>) {
    let Some(tray) = app.tray_by_id(TRAY) else {
        return;
    };
    match build_menu(app) {
        Ok(menu) => {
            if let Err(err) = tray.set_menu(Some(menu)) {
                log::error!("couldn't update tray menu: {err}");
            }
        }
        Err(err) => log::error!("couldn't build tray menu: {err}"),
    }
}

fn build_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let st: &AppState = state(app);
    let config = st.config();
    let running = st.player().is_running();
    let login = app.autolaunch().is_enabled().unwrap_or(false);

    let show = MenuItem::with_id(
        app,
        "show",
        "Show Player",
        config.server.is_some(),
        None::<&str>,
    )?;
    let player =
        CheckMenuItem::with_id(app, "player", "Player Running", true, running, None::<&str>)?;
    let server = server_submenu(app, st)?;
    let window = window_submenu(app, &config.window)?;
    let start_player = CheckMenuItem::with_id(
        app,
        "start-player",
        "Start Player on Launch",
        true,
        config.start_player,
        None::<&str>,
    )?;
    let login = CheckMenuItem::with_id(app, "login", "Launch at Login", true, login, None::<&str>)?;
    let about = PredefinedMenuItem::about(
        app,
        Some("About Lyrion Minim"),
        Some(AboutMetadata {
            name: Some("Lyrion Minim".into()),
            version: Some(app.package_info().version.to_string()),
            comments: Some("A minimal menu bar client for Lyrion Music Server.".into()),
            license: Some("GPL-3.0-or-later".into()),
            website: Some("https://github.com/longshadowdev/lyrion-minim".into()),
            website_label: Some("GitHub".into()),
            ..Default::default()
        }),
    )?;
    let auto_update = CheckMenuItem::with_id(
        app,
        "auto-update",
        "Check for Updates Automatically",
        true,
        config.check_for_updates,
        None::<&str>,
    )?;
    let status = st.update_status();
    let (update_label, update_enabled) = match &status {
        UpdateStatus::Idle => ("Check for Updates…".to_string(), true),
        UpdateStatus::Checking => ("Checking for Updates…".to_string(), false),
        UpdateStatus::Available(v) => (format!("Install Update {v}…"), true),
        UpdateStatus::Installing => ("Installing Update…".to_string(), false),
    };
    let update = MenuItem::with_id(app, "update", update_label, update_enabled, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Lyrion Minim", true, None::<&str>)?;

    // An available update also goes at the top of the menu, where it's seen.
    let banner = match &status {
        UpdateStatus::Available(v) => Some(MenuItem::with_id(
            app,
            "update-top",
            format!("Update Available: {v}…"),
            true,
            None::<&str>,
        )?),
        _ => None,
    };
    let seps = [
        PredefinedMenuItem::separator(app)?,
        PredefinedMenuItem::separator(app)?,
        PredefinedMenuItem::separator(app)?,
        PredefinedMenuItem::separator(app)?,
    ];
    let mut items: Vec<&dyn IsMenuItem<R>> = Vec::new();
    if let Some(banner) = &banner {
        items.push(banner);
        items.push(&seps[0]);
    }
    items.extend([
        &show as &dyn IsMenuItem<R>,
        &seps[1],
        &player,
        &server,
        &window,
        &seps[2],
        &start_player,
        &login,
        &auto_update,
        &seps[3],
        &about,
        &update,
        &quit,
    ]);
    Menu::with_items(app, &items)
}

fn server_submenu<R: Runtime>(app: &AppHandle<R>, st: &AppState) -> tauri::Result<Submenu<R>> {
    let config = st.config();
    let discovered = st.discovered();
    let selected = config.server.as_ref();

    let mut items: Vec<Box<dyn IsMenuItem<R>>> = vec![
        Box::new(CheckMenuItem::with_id(
            app,
            "autodetect",
            "Auto-detect",
            true,
            config.autodetect,
            None::<&str>,
        )?),
        Box::new(PredefinedMenuItem::separator(app)?),
    ];

    for (i, d) in discovered.iter().enumerate() {
        let label = format!("{} ({})", d.name, d.server.host);
        let checked = selected == Some(&d.server);
        items.push(Box::new(CheckMenuItem::with_id(
            app,
            format!("server-{i}"),
            label,
            true,
            checked,
            None::<&str>,
        )?));
    }
    // A manually entered server that discovery didn't find still gets shown.
    if let Some(s) = selected.filter(|s| !discovered.iter().any(|d| &d.server == *s)) {
        items.push(Box::new(CheckMenuItem::with_id(
            app,
            "server-current",
            format!("{}:{}", s.host, s.port),
            false,
            true,
            None::<&str>,
        )?));
    }
    if st.is_scanning() {
        items.push(Box::new(MenuItem::with_id(
            app,
            "scanning",
            "Searching…",
            false,
            None::<&str>,
        )?));
    } else if discovered.is_empty() && selected.is_none() {
        items.push(Box::new(MenuItem::with_id(
            app,
            "none",
            "No servers found",
            false,
            None::<&str>,
        )?));
    }

    items.push(Box::new(PredefinedMenuItem::separator(app)?));
    items.push(Box::new(MenuItem::with_id(
        app,
        "rescan",
        "Search Again",
        !st.is_scanning(),
        None::<&str>,
    )?));
    items.push(Box::new(MenuItem::with_id(
        app,
        "other",
        "Other Server…",
        true,
        None::<&str>,
    )?));

    let refs: Vec<&dyn IsMenuItem<R>> = items.iter().map(|b| b.as_ref()).collect();
    let title = match selected {
        Some(s) => format!("Server: {}", server_label(&discovered, s)),
        None => "Server".to_string(),
    };
    Submenu::with_id_and_items(app, "server", title, true, &refs)
}

const OPACITY_STEPS: [u8; 7] = [100, DEFAULT_OPACITY, 90, 80, 70, 60, 50];

fn window_submenu<R: Runtime>(
    app: &AppHandle<R>,
    prefs: &WindowPrefs,
) -> tauri::Result<Submenu<R>> {
    let check = |id: &str, text: &str, checked: bool| {
        CheckMenuItem::with_id(app, id, text, true, checked, None::<&str>)
    };
    let preset = |p: SizePreset, name: &str| {
        let (w, h) = p.size().unwrap_or_default();
        check(
            &format!("size-{name}"),
            &format!("{} ({w}×{h})", capitalise(name)),
            prefs.preset == p,
        )
    };
    let portrait = preset(SizePreset::Portrait, "portrait")?;
    let landscape = preset(SizePreset::Landscape, "landscape")?;
    let custom = (prefs.preset == SizePreset::Custom)
        .then(|| {
            let (w, h) = prefs.size();
            CheckMenuItem::with_id(
                app,
                "size-custom",
                format!("Custom ({w}×{h})"),
                false,
                true,
                None::<&str>,
            )
        })
        .transpose()?;

    let opacity_items = OPACITY_STEPS
        .iter()
        .map(|&o| {
            let label = if o == DEFAULT_OPACITY {
                format!("{o}% (Default)")
            } else {
                format!("{o}%")
            };
            check(&format!("opacity-{o}"), &label, prefs.opacity() == o)
        })
        .collect::<tauri::Result<Vec<_>>>()?;
    let opacity_refs: Vec<&dyn IsMenuItem<R>> = opacity_items
        .iter()
        .map(|i| i as &dyn IsMenuItem<R>)
        .collect();
    let opacity = Submenu::with_id_and_items(
        app,
        "opacity",
        format!("Opacity: {}%", prefs.opacity()),
        true,
        &opacity_refs,
    )?;

    let resizable = check("resizable", "Resizable", prefs.resizable)?;
    let floating = check("floating", "Floating Window", prefs.floating)?;
    let reset = MenuItem::with_id(app, "reset-window", "Reset Window", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let sep3 = PredefinedMenuItem::separator(app)?;

    let mut items: Vec<&dyn IsMenuItem<R>> = vec![&portrait, &landscape];
    if let Some(custom) = &custom {
        items.push(custom);
    }
    items.extend([
        &sep1 as &dyn IsMenuItem<R>,
        &resizable,
        &floating,
        &sep2,
        &opacity,
        &sep3,
        &reset,
    ]);
    Submenu::with_id_and_items(app, "window", "Window", true, &items)
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

fn server_label(discovered: &[crate::discovery::Discovered], s: &crate::config::Server) -> String {
    discovered
        .iter()
        .find(|d| &d.server == s)
        .map(|d| d.name.clone())
        .unwrap_or_else(|| s.host.clone())
}

fn on_menu_event<R: Runtime>(app: &AppHandle<R>, event: MenuEvent) {
    let st = state(app);
    let id = event.id().as_ref();
    match id {
        "show" => crate::show_main(app),
        "player" => {
            if st.player().is_running() {
                crate::stop_player(app);
            } else {
                crate::start_player(app);
            }
        }
        "autodetect" => {
            let config = st.update_config(|c| c.autodetect = !c.autodetect);
            if config.autodetect {
                crate::rescan(app);
            }
        }
        "rescan" => crate::rescan(app),
        "other" => crate::open_server_window(app),
        "size-portrait" | "size-landscape" => {
            let preset = if id == "size-portrait" {
                SizePreset::Portrait
            } else {
                SizePreset::Landscape
            };
            st.update_config(|c| c.window.preset = preset);
            window::apply(app);
        }
        "resizable" => {
            st.update_config(|c| c.window.resizable = !c.window.resizable);
            window::apply(app);
        }
        "floating" => window::set_floating(app, !st.config().window.floating),
        "reset-window" => {
            st.update_config(|c| c.window = WindowPrefs::default());
            window::apply(app);
        }
        "start-player" => {
            st.update_config(|c| c.start_player = !c.start_player);
        }
        "login" => {
            let autolaunch = app.autolaunch();
            let result = if autolaunch.is_enabled().unwrap_or(false) {
                autolaunch.disable()
            } else {
                autolaunch.enable()
            };
            if let Err(err) = result {
                log::error!("couldn't change launch at login: {err}");
            }
        }
        "update" | "update-top" => crate::updater::check_now(app),
        "auto-update" => {
            st.update_config(|c| c.check_for_updates = !c.check_for_updates);
        }
        "quit" => {
            st.player().stop();
            app.exit(0);
            return;
        }
        _ => {
            if let Some(o) = id
                .strip_prefix("opacity-")
                .and_then(|o| o.parse::<u8>().ok())
            {
                st.update_config(|c| c.window.opacity = o);
                window::apply(app);
            } else if let Some(i) = id
                .strip_prefix("server-")
                .and_then(|i| i.parse::<usize>().ok())
            {
                if let Some(d) = st.discovered().get(i) {
                    crate::select_server(app, d.server.clone());
                }
            }
        }
    }
    // Check items toggle themselves natively; rebuild so they match real state.
    refresh(app);
}
