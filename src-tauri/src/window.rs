//! The player window: placement, size, docked vs floating, and appearance.
//!
//! Docked (default): the window opens under the tray icon and hides when it
//! loses focus. Floating: it stays open, can be dragged, and reopens where
//! it was left.

use crate::config::WindowPrefs;
use crate::{lock, state, tray};
use serde::Serialize;
use std::time::{Duration, Instant};
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Runtime, WebviewWindow, Window,
    WindowEvent,
};
use tauri_plugin_positioner::{Position, WindowExt};

pub const MAIN: &str = "main";

/// A tray click that lands within this long after the window hid on blur is
/// the same click that caused the blur, so it must not re-open the window.
const BLUR_DEBOUNCE: Duration = Duration::from_millis(300);

/// What the player page needs to know to draw itself.
#[derive(Debug, Clone, Serialize)]
pub struct Appearance {
    /// 0.0..=1.0
    pub opacity: f64,
    /// Show the drag bar.
    pub floating: bool,
    /// Show the resize grip.
    pub resizable: bool,
}

impl From<&WindowPrefs> for Appearance {
    fn from(prefs: &WindowPrefs) -> Self {
        Self {
            opacity: f64::from(prefs.opacity()) / 100.0,
            floating: prefs.floating,
            resizable: prefs.resizable,
        }
    }
}

fn main_window<R: Runtime>(app: &AppHandle<R>) -> Option<WebviewWindow<R>> {
    app.get_webview_window(MAIN)
}

/// Push the current prefs to the window and the page. Call after any change.
pub fn apply<R: Runtime>(app: &AppHandle<R>) {
    let prefs = state(app).config().window;
    if let Some(window) = main_window(app) {
        let _ = window.set_resizable(prefs.resizable);
        let (w, h) = prefs.size();
        let _ = window.set_size(LogicalSize::new(w, h));
        if window.is_visible().unwrap_or(false) {
            place(&window, &prefs);
        }
    }
    let _ = app.emit_to(MAIN, "appearance", Appearance::from(&prefs));
}

fn place<R: Runtime>(window: &WebviewWindow<R>, prefs: &WindowPrefs) {
    if prefs.floating {
        if let Some((x, y)) = prefs.position.filter(|&p| on_screen(window, p)) {
            let _ = window.set_position(LogicalPosition::new(x, y));
            return;
        }
        // Never placed (or its monitor is gone): start under the tray icon.
    }
    // Linux trays don't report click positions, so there may be no tray rect.
    if window
        .move_window_constrained(Position::TrayCenter)
        .is_err()
    {
        place_top_right(window, prefs.size());
    }
}

/// Top-right of the monitor's usable area. Computed from the size we know
/// we set, because a never-shown window can report its size as zero.
fn place_top_right<R: Runtime>(window: &WebviewWindow<R>, (w, _h): (f64, f64)) {
    const MARGIN: f64 = 8.0;
    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten());
    let Some(m) = monitor else {
        return;
    };
    let scale = m.scale_factor();
    let area = m.work_area();
    let pos = area.position.to_logical::<f64>(scale);
    let size = area.size.to_logical::<f64>(scale);
    let x = pos.x + size.width - w - MARGIN;
    let _ = window.set_position(LogicalPosition::new(x.max(pos.x), pos.y + MARGIN));
}

/// Is a logical top-left position comfortably inside some connected monitor?
fn on_screen<R: Runtime>(window: &WebviewWindow<R>, (x, y): (f64, f64)) -> bool {
    let Ok(monitors) = window.available_monitors() else {
        return true;
    };
    monitors.iter().any(|m| {
        let scale = m.scale_factor();
        let pos = m.position().to_logical::<f64>(scale);
        let size = m.size().to_logical::<f64>(scale);
        // Require the top-left 40x40 (the drag bar area) to be visible.
        x + 40.0 > pos.x
            && x < pos.x + size.width - 40.0
            && y >= pos.y - 1.0
            && y < pos.y + size.height - 40.0
    })
}

pub fn show<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = main_window(app) else {
        return;
    };
    place(&window, &state(app).config().window);
    let _ = window.show();
    let _ = window.set_focus();
}

pub fn hide<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = main_window(app) {
        let _ = window.hide();
    }
    // Position and size are tracked in memory while the window is open;
    // write them out once rather than on every move/resize event.
    state(app).save_config();
}

pub fn toggle<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = main_window(app) else {
        return;
    };
    if window.is_visible().unwrap_or(false) {
        hide(app);
        return;
    }
    let recently_hidden = lock(&state(app).blur_hidden_at)
        .take()
        .is_some_and(|t| t.elapsed() < BLUR_DEBOUNCE);
    if !recently_hidden {
        show(app);
    }
}

/// Toggle floating. When it turns on, show the window so the drag bar is
/// visible and the user can move it straight away.
pub fn set_floating<R: Runtime>(app: &AppHandle<R>, floating: bool) {
    let st = state(app);
    let visible_pos = main_window(app)
        .filter(|w| w.is_visible().unwrap_or(false))
        .and_then(|w| logical_position(w.as_ref().window()));
    st.update_config(|c| {
        c.window.floating = floating;
        if floating && c.window.position.is_none() {
            c.window.position = visible_pos;
        }
    });
    apply(app);
    if floating {
        show(app);
    }
}

fn logical_position<R: Runtime>(window: Window<R>) -> Option<(f64, f64)> {
    let scale = window.scale_factor().ok()?;
    let pos = window.outer_position().ok()?.to_logical::<f64>(scale);
    Some((pos.x, pos.y))
}

pub fn on_event<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    let app = window.app_handle();
    let st = state(app);
    let visible = || window.is_visible().unwrap_or(false);
    match event {
        WindowEvent::Focused(false) => {
            if !st.config().window.floating && visible() {
                *lock(&st.blur_hidden_at) = Some(Instant::now());
                hide(app);
            }
        }
        WindowEvent::Moved(_) => {
            if st.config().window.floating && visible() {
                if let Some(pos) = logical_position(window.clone()) {
                    st.update_config_quiet(|c| c.window.position = Some(pos));
                }
            }
        }
        WindowEvent::Resized(size) => {
            let prefs = st.config().window;
            if !prefs.resizable || !visible() || size.width == 0 || size.height == 0 {
                return;
            }
            let Ok(scale) = window.scale_factor() else {
                return;
            };
            let logical = size.to_logical::<f64>(scale);
            let was_custom = prefs.preset == crate::config::SizePreset::Custom;
            let mut changed = false;
            st.update_config_quiet(|c| {
                changed = c.window.record_resize(logical.width, logical.height)
            });
            if changed && !was_custom {
                tray::refresh(app);
            }
        }
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            hide(app);
        }
        _ => {}
    }
}

#[tauri::command]
pub fn get_appearance(app: AppHandle) -> Appearance {
    Appearance::from(&state(&app).config().window)
}
