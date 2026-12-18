//! The player window: placement, size, docked vs floating, and appearance.
//!
//! Docked (default): the window opens under the tray icon and hides when it
//! loses focus. Floating: it stays open, can be dragged, and reopens where
//! it was left.

use crate::config::WindowPrefs;
use crate::{lock, state, tray};
use serde::Serialize;
use std::time::{Duration, Instant};
use tauri::tray::TrayIconEvent;
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, PhysicalPosition, Runtime,
    WebviewWindow, Window, WindowEvent,
};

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
    dock(window, prefs.size());
}

/// Gap kept between the docked window and the screen edges.
const MARGIN: f64 = 8.0;

/// A rectangle in one unit system (here, a monitor's physical pixels).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Where a docked window of `size` goes: centred under the tray icon and just
/// below it, then kept inside the monitor's usable `area` with `margin` to
/// spare. With no icon position (Linux doesn't report one), top-right.
/// A tray at the bottom of the screen (Windows) puts the window above it.
pub fn dock_position(
    tray: Option<Rect>,
    area: Rect,
    (w, h): (f64, f64),
    margin: f64,
) -> (f64, f64) {
    let tray = tray.unwrap_or(Rect {
        x: area.x + area.w,
        y: area.y + margin,
        w: 0.0,
        h: 0.0,
    });
    let clamp = |v: f64, min: f64, max: f64| if max < min { min } else { v.clamp(min, max) };
    let x = clamp(
        tray.x + tray.w / 2.0 - w / 2.0,
        area.x + margin,
        area.x + area.w - w - margin,
    );
    let below = (tray.y + tray.h).max(area.y);
    let y = clamp(below, area.y, area.y + area.h - h - margin);
    (x, y)
}

/// Dock the window under the tray icon, using the size we set rather than
/// the window's reported size, which lags behind a resize.
fn dock<R: Runtime>(window: &WebviewWindow<R>, (w, h): (f64, f64)) {
    let tray = *lock(&state(window.app_handle()).tray_rect);
    let monitor = tray
        .and_then(|t| {
            window
                .monitor_from_point(t.x + t.w / 2.0, t.y + t.h / 2.0)
                .ok()
                .flatten()
        })
        .or_else(|| window.current_monitor().ok().flatten())
        .or_else(|| window.primary_monitor().ok().flatten());
    let Some(m) = monitor else {
        return;
    };
    let scale = m.scale_factor();
    let area = m.work_area();
    let area = Rect {
        x: area.position.x as f64,
        y: area.position.y as f64,
        w: area.size.width as f64,
        h: area.size.height as f64,
    };
    let (x, y) = dock_position(tray, area, (w * scale, h * scale), MARGIN * scale);
    let _ = window.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
}

/// Remember where the tray icon is (physical pixels) from a tray event.
pub fn record_tray_rect<R: Runtime>(app: &AppHandle<R>, event: &TrayIconEvent) {
    let rect = match event {
        TrayIconEvent::Click { rect, .. }
        | TrayIconEvent::DoubleClick { rect, .. }
        | TrayIconEvent::Enter { rect, .. }
        | TrayIconEvent::Move { rect, .. }
        | TrayIconEvent::Leave { rect, .. } => rect,
        _ => return,
    };
    // tray-icon reports physical pixels, so the scale factor here is unused.
    let pos = rect.position.to_physical::<f64>(1.0);
    let size = rect.size.to_physical::<f64>(1.0);
    if size.width > 0.0 && size.height > 0.0 {
        *lock(&state(app).tray_rect) = Some(Rect {
            x: pos.x,
            y: pos.y,
            w: size.width,
            h: size.height,
        });
    }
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

#[cfg(test)]
mod tests {
    use super::{dock_position, Rect};

    // A 1512x982 screen with a 37 px menu bar, in points.
    const AREA: Rect = Rect {
        x: 0.0,
        y: 37.0,
        w: 1512.0,
        h: 945.0,
    };
    const fn icon(x: f64) -> Option<Rect> {
        Some(Rect {
            x,
            y: 0.0,
            w: 30.0,
            h: 37.0,
        })
    }

    #[test]
    fn centred_under_an_icon_with_room() {
        assert_eq!(
            dock_position(icon(700.0), AREA, (440.0, 710.0), 8.0),
            (495.0, 37.0)
        );
    }

    #[test]
    fn wide_window_near_the_right_edge_stays_on_screen() {
        // Landscape under an icon 300 pt from the right edge.
        let (x, _) = dock_position(icon(1212.0), AREA, (940.0, 580.0), 8.0);
        assert_eq!(x, 1512.0 - 940.0 - 8.0);
    }

    #[test]
    fn icon_near_the_left_edge() {
        let (x, _) = dock_position(icon(10.0), AREA, (440.0, 710.0), 8.0);
        assert_eq!(x, 8.0);
    }

    #[test]
    fn taskbar_at_the_bottom_puts_the_window_above_it() {
        let area = Rect {
            x: 0.0,
            y: 0.0,
            w: 1920.0,
            h: 1032.0,
        };
        let tray = Some(Rect {
            x: 1700.0,
            y: 1040.0,
            w: 24.0,
            h: 40.0,
        });
        assert_eq!(
            dock_position(tray, area, (440.0, 710.0), 8.0),
            (1472.0, 314.0)
        );
    }

    #[test]
    fn no_icon_means_top_right() {
        assert_eq!(
            dock_position(None, AREA, (440.0, 710.0), 8.0),
            (1064.0, 45.0)
        );
    }

    #[test]
    fn window_bigger_than_the_screen_pins_top_left() {
        let small = Rect {
            x: 0.0,
            y: 25.0,
            w: 800.0,
            h: 575.0,
        };
        assert_eq!(
            dock_position(icon(700.0), small, (940.0, 710.0), 8.0),
            (8.0, 25.0)
        );
    }
}
