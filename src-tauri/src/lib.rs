//! Desktop Widgets: the "main" part of the app. It creates the widget windows,
//! the tray icon (bottom-right of the taskbar) and the settings window.

mod calendar;
mod commands;
mod desktop;
mod extras;
mod http;
mod ics;
mod migrate;
mod news;
mod notion;
mod secret;
mod services;
mod spotify;
mod store;
mod system;
mod tray;
mod updater;
mod widgets;

use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_autostart::ManagerExt as _;

pub const MAX_CLOCK_CITIES: usize = 3;
const AUTOSTART_ARG: &str = "--autostart";

/// Settings for Windows' web engine (WebView2), used by every window. All windows must use
/// exactly the same ones. The first part is Tauri's normal setting; `--process-per-site`
/// lets all the widgets share one web process instead of one each, which saves a lot of memory.
/// Pages may only ever show the app's own files. Any attempt to load another page
/// (a link, a redirect, a dropped file) is blocked; web links open in your normal browser
/// through `open_external` instead.
pub fn is_app_url(url: &url::Url) -> bool {
    match url.scheme() {
        "tauri" => url.host_str() == Some("localhost"),
        "http" | "https" => url.host_str() == Some("tauri.localhost"),
        _ => false,
    }
}

pub const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --process-per-site";

pub struct AppState {
    pub store: Arc<store::Store>,
    pub http: reqwest::Client,
    pub spotify: spotify::Spotify,
    pub calendars: calendar::Calendars,
    pub news: news::News,
    pub notion: notion::Notion,
    pub sampler: Mutex<Option<system::Sampler>>,
    pub update: updater::UpdateState,
    pub photos_dir: PathBuf,
    /// True once "Quit" was clicked, so closing windows doesn't bring them back.
    pub quitting: AtomicBool,
    /// Widget windows we are closing on purpose.
    pub closing: Mutex<HashSet<String>>,
}

pub fn app_state(app: &AppHandle) -> tauri::State<'_, AppState> {
    app.state::<AppState>()
}

/// The settings the pages are allowed to see. Secrets (calendar links, Spotify sign-in)
/// are never included.
pub fn public_settings(app: &AppHandle) -> Value {
    let state = app_state(app);
    let s = state.store.get().clone();
    let presets: Vec<Value> = news::PRESETS
        .iter()
        .map(|p| json!({ "id": p.id, "name": p.name, "enabled": s.news_sources.iter().any(|x| x.url == p.url) }))
        .collect();
    let custom: Vec<Value> = s
        .news_sources
        .iter()
        .filter(|x| !news::PRESETS.iter().any(|p| p.url == x.url))
        .map(|x| json!({ "name": x.name, "url": x.url }))
        .collect();
    let widgets: serde_json::Map<String, Value> = s
        .widgets
        .iter()
        .map(|(k, v)| (k.clone(), json!({ "enabled": v.enabled, "large": v.large })))
        .collect();
    json!({
        "units": s.units,
        "city": s.city,
        "spotifyClientId": s.spotify_client_id,
        "spotifyConnected": spotify::is_connected(&state.store),
        "spotifyRedirectUri": spotify::REDIRECT_URI,
        // Plain file paths; bridge.js turns them into links the pages can show.
        "photos": s.photos.iter().filter(|p| commands::is_our_photo(&state.photos_dir, std::path::Path::new(p))).collect::<Vec<_>>(),
        "photoInterval": s.photo_interval,
        "calendars": calendar::public_list(&state.store),
        "newsPresets": presets,
        "newsCustom": custom,
        "newsCount": s.news_sources.len(),
        "clockCities": s.clock_cities,
        "clock24h": s.clock24h,
        "countdowns": s.countdowns,
        "notionConnected": notion::is_connected(&state.store),
        "notionTitle": notion::title(&state.store),
        "currencyBase": s.currency_base,
        "currencyTargets": s.currency_targets,
        "currencies": extras::CURRENCIES.iter().map(|(c, n)| json!({ "code": c, "name": n })).collect::<Vec<_>>(),
        "startWithWindows": s.start_with_windows,
        "locked": s.locked,
        "widgets": widgets,
        "version": app.package_info().version.to_string(),
        "update": updater::status(app),
    })
}

/// Tells every open page that settings changed.
pub fn broadcast(app: &AppHandle) {
    let _ = app.emit("settings-changed", public_settings(app));
}

pub fn open_settings(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let built = WebviewWindowBuilder::new(app, "settings", WebviewUrl::App("settings/settings.html".into()))
        .title("Desktop Widgets – Settings")
        .inner_size(560.0, 760.0)
        .min_inner_size(480.0, 500.0)
        .background_color(tauri::window::Color(28, 28, 30, 255))
        .additional_browser_args(BROWSER_ARGS)
        .on_navigation(is_app_url)
        .center()
        .build();
    match built {
        Ok(w) => {
            let _ = w.set_focus();
        }
        Err(e) => eprintln!("Could not open settings: {e}"),
    }
}

/// Turns "Start with Windows" on or off to match the setting.
pub fn apply_autostart(app: &AppHandle) {
    // When running from source, don't register the temporary development build.
    if cfg!(debug_assertions) {
        return;
    }
    let on = app_state(app).store.get().start_with_windows;
    let al = app.autolaunch();
    let result = match (on, al.is_enabled()) {
        (true, Ok(false)) | (true, Err(_)) => al.enable(),
        (false, Ok(true)) => al.disable(),
        _ => Ok(()),
    };
    if let Err(e) = result {
        eprintln!("Could not change Start with Windows: {e}");
    }
}

pub fn quit(app: &AppHandle) {
    let state = app_state(app);
    state.quitting.store(true, Ordering::SeqCst);
    state.store.flush();
    app.exit(0);
}

/// Checks Spotify every few seconds while the Spotify widget is showing.
fn start_spotify_polling(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            let state = app_state(&app);
            let enabled = state.store.get().widget("spotify").enabled;
            let delay = if enabled {
                let s = state.spotify.now_playing(&state.store, &state.http).await;
                let delay = if s["connected"] != true || s["error"].is_string() {
                    10
                } else if s["isPlaying"] == true {
                    3
                } else {
                    6
                };
                *state.spotify.last.lock().unwrap_or_else(|e| e.into_inner()) = Some(s.clone());
                let _ = app.emit("spotify-state", s);
                delay
            } else {
                // Nobody is looking: don't use the network at all.
                60
            };
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(delay)) => {}
                _ = state.spotify.poke.notified() => {}
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        // Only one copy of the app: opening it again just shows Settings.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| open_settings(app)))
        .plugin(tauri_plugin_autostart::Builder::new().args([AUTOSTART_ARG]).app_name("Desktop Widgets").build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let photos_dir = data_dir.join("photos");
            let (store, _existed) = store::Store::load(data_dir.join("settings.json"));
            let store = Arc::new(store);

            // First start after upgrading from the old Electron version: bring settings over.
            if let Ok(roaming) = app.path().data_dir() {
                let was_migrated = store.get().migrated;
                migrate::run(&store, &migrate::old_app_dir(&roaming), &photos_dir);
                if !was_migrated {
                    // The old app saved positions in "logical" pixels; this one uses real pixels.
                    let scale = widgets::primary_scale(&handle);
                    store.update(|s| {
                        for w in s.widgets.values_mut() {
                            if let Some(b) = w.bounds.as_mut() {
                                b.x *= scale;
                                b.y *= scale;
                            }
                        }
                    });
                }
            }
            store.flush();
            store.start_autosave();

            app.manage(AppState {
                store: store.clone(),
                http: http::client(),
                spotify: spotify::Spotify::default(),
                calendars: calendar::Calendars::default(),
                news: news::News::default(),
                notion: notion::Notion::default(),
                sampler: Mutex::new(None),
                update: updater::UpdateState::default(),
                photos_dir,
                quitting: AtomicBool::new(false),
                closing: Mutex::new(HashSet::new()),
            });

            tray::create(&handle)?;
            app.on_menu_event(|app, event| widgets::on_menu(app, event.id().as_ref()));

            let enabled: Vec<&str> =
                store::WIDGET_KINDS.iter().copied().filter(|k| store.get().widget(k).enabled).collect();
            for kind in enabled {
                widgets::create(&handle, kind);
            }
            start_spotify_polling(&handle);
            apply_autostart(&handle);
            updater::start_background_checks(&handle);

            // Every 20 seconds, move back widgets that ended up off-screen (monitor unplugged).
            let h = handle.clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(20)).await;
                    let h2 = h.clone();
                    let _ = h.run_on_main_thread(move || widgets::ensure_all_on_screen(&h2));
                }
            });

            // The old version (1.x) still running would show a second set of widgets.
            #[cfg(windows)]
            {
                let h = handle.clone();
                std::thread::spawn(move || {
                    let old = migrate::old_version_running();
                    if old.is_empty() {
                        return;
                    }
                    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
                    h.dialog()
                        .message(
                            "The old version of Desktop Widgets is still running, so you would see two sets of widgets.\n\n\
                             Close the old version now? (Your settings were already copied over. Afterwards you can delete \
                             the old \"Desktop Widgets\" folder you unzipped.)",
                        )
                        .title("Desktop Widgets")
                        .buttons(MessageDialogButtons::OkCancelCustom("Close old version".into(), "Leave it".into()))
                        .show(move |yes| {
                            if yes {
                                migrate::close_old_version(&old);
                            }
                        });
                });
            }

            // First run: open settings so it's obvious what to do (but not when Windows
            // starts the app at login).
            let from_login = std::env::args().any(|a| a == AUTOSTART_ARG);
            let s = store.get().clone();
            if !from_login && s.city.is_none() && s.spotify_client_id.is_empty() {
                open_settings(&handle);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::update_settings,
            commands::search_city,
            commands::get_weather,
            commands::get_claude_status,
            commands::get_calendar,
            commands::calendar_add,
            commands::calendar_remove,
            commands::get_news,
            commands::news_set_preset,
            commands::news_add,
            commands::news_remove,
            commands::spotify_connect,
            commands::spotify_disconnect,
            commands::spotify_state,
            commands::spotify_control,
            commands::choose_photos,
            commands::clear_photos,
            commands::open_settings,
            commands::open_external,
            commands::show_widget_menu,
            commands::get_battery,
            commands::get_system_stats,
            commands::get_notes,
            commands::save_notes,
            commands::get_todos,
            commands::save_todos,
            commands::get_sun_air,
            commands::get_rates,
            commands::get_notion,
            commands::notion_set_done,
            commands::notion_connect,
            commands::notion_disconnect,
            commands::check_update,
            commands::install_update,
        ])
        .build(tauri::generate_context!())
        .expect("error while starting Desktop Widgets");

    app.run(|app, event| match event {
        // Closing the settings window must not quit the app: it keeps running in the tray.
        RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
        RunEvent::Exit => {
            if let Some(state) = app.try_state::<AppState>() {
                state.quitting.store(true, Ordering::SeqCst);
                state.store.flush();
            }
        }
        _ => {}
    });
}
