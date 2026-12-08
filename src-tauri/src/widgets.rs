//! Widget windows: creating them, where they go, hiding/showing, resizing, and the
//! right-click menu.

use crate::store::{Pos, WIDGET_KINDS};
use crate::{app_state, broadcast, tray};
use tauri::menu::{CheckMenuItemBuilder, MenuBuilder, MenuItemBuilder};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

// Sizes in logical pixels (they grow with Windows' display scaling).
const SMALL: f64 = 158.0;
const MEDIUM: f64 = 338.0;
const GAP: f64 = 16.0;
const MARGIN: f64 = 28.0;

pub struct Spec {
    pub kind: &'static str,
    pub title: &'static str,
    pub size: (f64, f64),
    pub large: Option<(f64, f64)>,
    pub refreshable: bool,
}

pub const SPECS: [Spec; 17] = [
    Spec { kind: "spotify", title: "Spotify", size: (MEDIUM, SMALL), large: None, refreshable: false },
    Spec { kind: "weather", title: "Weather", size: (MEDIUM, SMALL), large: None, refreshable: true },
    Spec { kind: "battery", title: "Battery", size: (SMALL, SMALL), large: None, refreshable: false },
    Spec { kind: "photo", title: "Photo", size: (SMALL, SMALL), large: Some((MEDIUM, MEDIUM + GAP)), refreshable: false },
    Spec { kind: "claude", title: "Claude Status", size: (MEDIUM, SMALL), large: None, refreshable: true },
    Spec { kind: "calendar", title: "Calendar", size: (MEDIUM, SMALL), large: None, refreshable: true },
    Spec { kind: "news", title: "News", size: (MEDIUM, SMALL), large: Some((MEDIUM, MEDIUM + GAP)), refreshable: true },
    Spec { kind: "clock", title: "World Clock", size: (MEDIUM, SMALL), large: None, refreshable: false },
    Spec { kind: "system", title: "System Monitor", size: (MEDIUM, SMALL), large: None, refreshable: false },
    Spec { kind: "notes", title: "Notes", size: (MEDIUM, SMALL), large: Some((MEDIUM, MEDIUM + GAP)), refreshable: false },
    Spec { kind: "todo", title: "To-Do", size: (MEDIUM, SMALL), large: Some((MEDIUM, MEDIUM + GAP)), refreshable: false },
    Spec { kind: "timer", title: "Timer", size: (SMALL, SMALL), large: None, refreshable: false },
    Spec { kind: "month", title: "Month", size: (SMALL, SMALL), large: None, refreshable: false },
    Spec { kind: "countdown", title: "Countdown", size: (SMALL, SMALL), large: None, refreshable: false },
    Spec { kind: "sunair", title: "Sun & Air", size: (MEDIUM, SMALL), large: None, refreshable: true },
    Spec { kind: "currency", title: "Currency", size: (MEDIUM, SMALL), large: None, refreshable: true },
    Spec { kind: "notion", title: "Notion", size: (MEDIUM, SMALL), large: Some((MEDIUM, MEDIUM + GAP)), refreshable: true },
];

pub fn spec(kind: &str) -> Option<&'static Spec> {
    SPECS.iter().find(|s| s.kind == kind)
}

pub fn label(kind: &str) -> String {
    format!("widget-{kind}")
}

pub fn kind_of(label: &str) -> Option<&'static str> {
    let k = label.strip_prefix("widget-")?;
    WIDGET_KINDS.iter().copied().find(|w| *w == k)
}

fn size_for(kind: &str, large: bool) -> (f64, f64) {
    let s = spec(kind).expect("known widget");
    if large {
        s.large.unwrap_or(s.size)
    } else {
        s.size
    }
}

/// A screen's usable area (without the taskbar), in physical pixels, and its scaling.
#[derive(Clone, Copy, Debug)]
struct Area {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    scale: f64,
}

fn areas(app: &AppHandle) -> Vec<Area> {
    app.available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let wa = m.work_area();
            Area {
                x: wa.position.x as f64,
                y: wa.position.y as f64,
                w: wa.size.width as f64,
                h: wa.size.height as f64,
                scale: m.scale_factor(),
            }
        })
        .collect()
}

fn primary_area(app: &AppHandle) -> Area {
    app.primary_monitor()
        .ok()
        .flatten()
        .map(|m| {
            let wa = m.work_area();
            Area {
                x: wa.position.x as f64,
                y: wa.position.y as f64,
                w: wa.size.width as f64,
                h: wa.size.height as f64,
                scale: m.scale_factor(),
            }
        })
        .or_else(|| areas(app).into_iter().next())
        .unwrap_or(Area { x: 0.0, y: 0.0, w: 1920.0, h: 1040.0, scale: 1.0 })
}

pub fn primary_scale(app: &AppHandle) -> f64 {
    primary_area(app).scale
}

/// Where a widget goes the first time (a tidy grid in the top-right of the main screen).
fn default_pos(app: &AppHandle, kind: &str, large: bool) -> Pos {
    let a = primary_area(app);
    let s = a.scale;
    let right = a.x + a.w - MARGIN * s;
    let col1 = right - MEDIUM * s;
    let col2 = col1 - (MEDIUM + GAP) * s;
    let col3 = col2 - (MEDIUM + GAP) * s;
    let col4 = col3 - (MEDIUM + GAP) * s;
    let half = (SMALL + GAP + 6.0) * s;
    let top = a.y + MARGIN * s;
    let row = |n: f64| top + n * (SMALL + GAP) * s;
    let (x, y) = match kind {
        "spotify" => (col1, row(0.0)),
        "weather" => (col1, row(1.0)),
        "battery" => (col1, row(2.0)),
        "photo" => (col1 + half, row(2.0)),
        "claude" => (col1, row(3.0)),
        "calendar" => (col2, row(0.0)),
        "news" => (col2, row(1.0)),
        "clock" => (col2, row(2.0)),
        "system" => (col2, row(3.0)),
        "notes" => (col3, row(0.0)),
        "todo" => (col3, row(1.0)),
        "sunair" => (col3, row(2.0)),
        "currency" => (col3, row(3.0)),
        "timer" => (col4, row(0.0)),
        "month" => (col4 + half, row(0.0)),
        "countdown" => (col4, row(1.0)),
        "notion" => (col4, row(2.0)),
        _ => (col4 + half, row(1.0)),
    };
    let (w, h) = size_for(kind, large);
    clamp(Pos { x, y }, w * s, h * s, a)
}

/// Moves a rectangle so it fits inside `a` (if it can).
fn clamp(p: Pos, w: f64, h: f64, a: Area) -> Pos {
    let x = p.x.min(a.x + a.w - w).max(a.x);
    let y = p.y.min(a.y + a.h - h).max(a.y);
    Pos { x, y }
}

/// True if enough of the widget is on some screen to grab it.
fn is_on_screen(app: &AppHandle, p: Pos) -> bool {
    areas(app)
        .iter()
        .any(|a| p.x + 40.0 > a.x && p.y + 40.0 > a.y && p.x < a.x + a.w - 40.0 && p.y < a.y + a.h - 40.0)
}

pub fn create(app: &AppHandle, kind: &str) {
    let Some(sp) = spec(kind) else { return };
    let lbl = label(kind);
    if app.get_webview_window(&lbl).is_some() {
        return;
    }
    let state = app_state(app);
    let ws = state.store.get().widget(kind);
    let (w, h) = size_for(kind, ws.large);
    let pos = match ws.bounds {
        Some(b) if is_on_screen(app, b) => b,
        _ => default_pos(app, kind, ws.large),
    };

    let built = WebviewWindowBuilder::new(app, &lbl, WebviewUrl::App(format!("widgets/{kind}.html").into()))
        .title(sp.title)
        .inner_size(w, h)
        .decorations(false)
        .transparent(true)
        .background_color(tauri::window::Color(0, 0, 0, 0))
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .skip_taskbar(true)
        .shadow(false)
        .always_on_bottom(true)
        .focused(false)
        .visible(false)
        .additional_browser_args(crate::BROWSER_ARGS)
        .on_navigation(crate::is_app_url)
        .build();
    let win = match built {
        Ok(w) => w,
        Err(e) => {
            eprintln!("Could not create the {kind} widget: {e}");
            return;
        }
    };
    let _ = win.set_position(PhysicalPosition::new(pos.x.round() as i32, pos.y.round() as i32));
    crate::desktop::pin(&win);
    crate::desktop::show_no_activate(&win);

    let handle = app.clone();
    let k = kind.to_string();
    win.on_window_event(move |e| match e {
        // When you click away (for example after typing a note), the widget goes back behind.
        WindowEvent::Focused(false) => {
            if let Some(w) = handle.get_webview_window(&label(&k)) {
                crate::desktop::to_bottom(&w);
            }
        }
        WindowEvent::Moved(p) => {
            let state = app_state(&handle);
            state.store.update(|s| s.widget_mut(&k).bounds = Some(Pos { x: p.x as f64, y: p.y as f64 }));
        }
        WindowEvent::CloseRequested { api, .. } => {
            // Alt+F4 on a widget hides it (and unticks it in the menus) instead of
            // leaving it closed but still "on".
            api.prevent_close();
            let h = handle.clone();
            let k = k.clone();
            let _ = handle.run_on_main_thread(move || set_enabled(&h, &k, false));
        }
        WindowEvent::Destroyed => {
            let state = app_state(&handle);
            let on_purpose = state.closing.lock().unwrap_or_else(|e| e.into_inner()).remove(&label(&k));
            if !on_purpose && !state.quitting.load(std::sync::atomic::Ordering::SeqCst) {
                // Windows closed it (for example when Explorer restarts). Bring it back.
                let h = handle.clone();
                let k = k.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                    let enabled = app_state(&h).store.get().widget(&k).enabled;
                    if enabled {
                        let h2 = h.clone();
                        let _ = h.run_on_main_thread(move || create(&h2, &k));
                    }
                });
            }
        }
        _ => {}
    });
}

fn destroy(app: &AppHandle, kind: &str) {
    let lbl = label(kind);
    if let Some(w) = app.get_webview_window(&lbl) {
        app_state(app).closing.lock().unwrap_or_else(|e| e.into_inner()).insert(lbl);
        let _ = w.destroy();
    }
}

pub fn set_enabled(app: &AppHandle, kind: &str, enabled: bool) {
    if spec(kind).is_none() {
        return;
    }
    let state = app_state(app);
    state.store.update(|s| s.widget_mut(kind).enabled = enabled);
    if enabled {
        create(app, kind);
    } else {
        destroy(app, kind);
    }
    match kind {
        "spotify" => state.spotify.poke.notify_one(),
        // Free the counters when nobody is looking at them.
        "system" if !enabled => *state.sampler.lock().unwrap_or_else(|e| e.into_inner()) = None,
        _ => {}
    }
    tray::refresh(app);
    broadcast(app);
}

pub fn set_large(app: &AppHandle, kind: &str, large: bool) {
    let Some(sp) = spec(kind) else { return };
    if sp.large.is_none() {
        return;
    }
    app_state(app).store.update(|s| s.widget_mut(kind).large = large);
    if let Some(win) = app.get_webview_window(&label(kind)) {
        let (w, h) = size_for(kind, large);
        let _ = win.set_resizable(true);
        let _ = win.set_size(tauri::LogicalSize::new(w, h));
        let _ = win.set_resizable(false);
        keep_inside_screen(app, &win, w, h);
    }
    broadcast(app);
}

/// After growing, slide the widget back so it doesn't hang off the edge of its screen.
fn keep_inside_screen(app: &AppHandle, win: &WebviewWindow, w: f64, h: f64) {
    let Ok(p) = win.outer_position() else { return };
    let pos = Pos { x: p.x as f64, y: p.y as f64 };
    let all = areas(app);
    let a = all
        .iter()
        .copied()
        .find(|a| pos.x >= a.x && pos.x < a.x + a.w && pos.y >= a.y && pos.y < a.y + a.h)
        .unwrap_or_else(|| primary_area(app));
    let fixed = clamp(pos, w * a.scale, h * a.scale, a);
    if fixed != pos {
        let _ = win.set_position(PhysicalPosition::new(fixed.x.round() as i32, fixed.y.round() as i32));
    }
}

pub fn reset_positions(app: &AppHandle) {
    let state = app_state(app);
    for kind in WIDGET_KINDS {
        let large = state.store.update(|s| {
            let w = s.widget_mut(kind);
            w.bounds = None;
            w.large
        });
        if let Some(win) = app.get_webview_window(&label(kind)) {
            let d = default_pos(app, kind, large);
            let _ = win.set_position(PhysicalPosition::new(d.x.round() as i32, d.y.round() as i32));
        }
    }
}

/// Moves back any widget that ended up off-screen (for example after unplugging a monitor).
pub fn ensure_all_on_screen(app: &AppHandle) {
    let state = app_state(app);
    for kind in WIDGET_KINDS {
        if let Some(win) = app.get_webview_window(&label(kind)) {
            let Ok(p) = win.outer_position() else { continue };
            if !is_on_screen(app, Pos { x: p.x as f64, y: p.y as f64 }) {
                let large = state.store.get().widget(kind).large;
                let d = default_pos(app, kind, large);
                let _ = win.set_position(PhysicalPosition::new(d.x.round() as i32, d.y.round() as i32));
            }
        }
    }
}

/// The right-click menu on a widget.
pub fn show_menu(app: &AppHandle, win: &WebviewWindow, kind: &str) -> tauri::Result<()> {
    let Some(sp) = spec(kind) else { return Ok(()) };
    let s = app_state(app).store.get().clone();
    let mut m = MenuBuilder::new(app);
    let mut extra = false;
    if kind == "photo" {
        m = m.item(&MenuItemBuilder::with_id("photos", "Choose photos…").build(app)?);
        extra = true;
    }
    if sp.large.is_some() {
        m = m.item(&CheckMenuItemBuilder::with_id(format!("large:{kind}"), "Large size").checked(s.widget(kind).large).build(app)?);
        extra = true;
    }
    if sp.refreshable {
        m = m.item(&MenuItemBuilder::with_id(format!("refresh:{kind}"), "Refresh now").build(app)?);
        extra = true;
    }
    if extra {
        m = m.separator();
    }
    let menu = m
        .item(&CheckMenuItemBuilder::with_id("lock", "Lock widget positions").checked(s.locked).build(app)?)
        .item(&MenuItemBuilder::with_id(format!("hide:{kind}"), format!("Hide {} widget", sp.title)).build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("settings", "Settings…").build(app)?)
        .build()?;
    win.popup_menu(&menu)
}

/// Handles clicks in the tray menu and the widget menus.
pub fn on_menu(app: &AppHandle, id: &str) {
    let state = app_state(app);
    match id {
        "settings" => crate::open_settings(app),
        "quit" => crate::quit(app),
        "lock" => {
            state.store.update(|s| s.locked = !s.locked);
            tray::refresh(app);
            broadcast(app);
        }
        "autostart" => {
            state.store.update(|s| s.start_with_windows = !s.start_with_windows);
            crate::apply_autostart(app);
            tray::refresh(app);
            broadcast(app);
        }
        "reset" => reset_positions(app),
        "update" => {
            let h = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = crate::updater::install(&h).await {
                    crate::updater::show_error(&h, &e);
                }
            });
        }
        "photos" => {
            let h = app.clone();
            tauri::async_runtime::spawn(async move {
                let _ = crate::commands::pick_photos(&h).await;
            });
        }
        _ => {
            if let Some((what, kind)) = id.split_once(':') {
                if spec(kind).is_none() {
                    return;
                }
                match what {
                    "toggle" => {
                        let on = state.store.get().widget(kind).enabled;
                        set_enabled(app, kind, !on);
                    }
                    "hide" => set_enabled(app, kind, false),
                    "large" => {
                        let large = state.store.get().widget(kind).large;
                        set_large(app, kind, !large);
                    }
                    "refresh" => {
                        let _ = app.emit("refresh", kind);
                    }
                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_widget_has_a_spec_and_page() {
        for k in WIDGET_KINDS {
            assert!(spec(k).is_some(), "{k}");
            assert_eq!(kind_of(&label(k)), Some(k));
            let page = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../ui/widgets/{k}.html"));
            assert!(page.is_file(), "missing {}", page.display());
        }
        assert_eq!(kind_of("widget-nope"), None);
    }

    /// Every command must be allowed somewhere (or it can't be used), and personal data
    /// commands only for the widgets, never for Settings.
    #[test]
    fn permissions_match_commands() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap();
        let build = read("build.rs");
        let list = &build[build.find("COMMANDS").unwrap()..build.find("];").unwrap()];
        let commands: Vec<&str> = list.split('"').skip(1).step_by(2).collect();
        assert!(commands.len() >= 30, "{commands:?}");
        let widgets = read("capabilities/widgets.json");
        let settings = read("capabilities/settings.json");
        let lib = read("src/lib.rs");
        for c in &commands {
            let perm = format!("\"allow-{}\"", c.replace('_', "-"));
            assert!(widgets.contains(&perm) || settings.contains(&perm), "{c} is not allowed anywhere");
            assert!(lib.contains(&format!("commands::{c},")), "{c} is not registered");
        }
        for private in ["get-notes", "save-notes", "get-todos", "save-todos"] {
            assert!(!settings.contains(private), "Settings must not reach {private}");
        }
        assert!(!widgets.contains("update-settings") && !widgets.contains("install-update"));
    }

    #[test]
    fn clamp_keeps_inside() {
        let a = Area { x: 0.0, y: 0.0, w: 1000.0, h: 800.0, scale: 1.0 };
        assert_eq!(clamp(Pos { x: 900.0, y: 700.0 }, 338.0, 354.0, a), Pos { x: 662.0, y: 446.0 });
        assert_eq!(clamp(Pos { x: -50.0, y: 10.0 }, 100.0, 100.0, a), Pos { x: 0.0, y: 10.0 });
    }
}
