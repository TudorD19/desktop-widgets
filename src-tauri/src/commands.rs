//! Everything the widget pages and the settings page can ask the app to do.
//! (They call these with `window.widgets.something()`, see ui/bridge.js.)
//!
//! Commands that can open or close windows are `async`: on Windows, creating a window
//! from a non-async command can freeze the app.

use crate::store::{City, ClockCity, Countdown, NewsSource, PHOTO_INTERVALS};
use crate::widgets::{self, spec};
use crate::{app_state, broadcast, public_settings, tray, AppState};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

type Res<T> = Result<T, String>;

/// Cuts text that pages send to a sensible length.
fn short(s: &str, max: usize) -> String {
    s.trim().chars().take(max).collect()
}

#[tauri::command]
pub async fn get_settings(app: AppHandle) -> Value {
    public_settings(&app)
}

#[tauri::command]
pub async fn update_settings(app: AppHandle, state: State<'_, AppState>, patch: Value) -> Res<Value> {
    let Some(p) = patch.as_object() else { return Err("Bad settings".into()) };
    let mut autostart_changed = false;
    let mut client_changed = false;
    state.store.update(|s| {
        if let Some(u) = p.get("units").and_then(Value::as_str) {
            if u == "celsius" || u == "fahrenheit" {
                s.units = u.to_string();
            }
        }
        if let Some(c) = p.get("city") {
            if c.is_null() {
                s.city = None;
            } else if let Ok(mut city) = serde_json::from_value::<City>(c.clone()) {
                let lat_ok = city.latitude.is_finite() && city.latitude.abs() <= 90.0;
                let lon_ok = city.longitude.is_finite() && city.longitude.abs() <= 180.0;
                if lat_ok && lon_ok && !city.name.trim().is_empty() {
                    city.name = short(&city.name, 80);
                    city.region = short(&city.region, 120);
                    city.timezone = city.timezone.filter(|t| t.parse::<chrono_tz::Tz>().is_ok());
                    s.city = Some(city);
                }
            }
        }
        if let Some(id) = p.get("spotifyClientId").and_then(Value::as_str) {
            let id = id.trim().chars().filter(|c| c.is_ascii_alphanumeric()).take(64).collect::<String>();
            client_changed = id != s.spotify_client_id;
            s.spotify_client_id = id;
        }
        if let Some(n) = p.get("photoInterval").and_then(Value::as_u64) {
            if let Ok(n) = u32::try_from(n) {
                if PHOTO_INTERVALS.contains(&n) {
                    s.photo_interval = n;
                }
            }
        }
        if let Some(b) = p.get("startWithWindows").and_then(Value::as_bool) {
            autostart_changed = b != s.start_with_windows;
            s.start_with_windows = b;
        }
        if let Some(b) = p.get("locked").and_then(Value::as_bool) {
            s.locked = b;
        }
        if let Some(b) = p.get("clock24h").and_then(Value::as_bool) {
            s.clock24h = b;
        }
        if let Some(list) = p.get("clockCities") {
            if let Ok(mut cities) = serde_json::from_value::<Vec<ClockCity>>(list.clone()) {
                cities.retain(|c| c.timezone.parse::<chrono_tz::Tz>().is_ok() && !c.name.trim().is_empty());
                for c in cities.iter_mut() {
                    c.name = short(&c.name, 60);
                }
                cities.truncate(crate::MAX_CLOCK_CITIES);
                s.clock_cities = cities;
            }
        }
        if let Some(list) = p.get("countdowns") {
            if let Ok(list) = serde_json::from_value::<Vec<Countdown>>(list.clone()) {
                s.countdowns = crate::extras::clean_countdowns(list);
            }
        }
        if let Some(b) = p.get("currencyBase").and_then(Value::as_str) {
            if crate::extras::is_currency(b) {
                s.currency_base = b.to_string();
            }
        }
        if let Some(list) = p.get("currencyTargets") {
            if let Ok(list) = serde_json::from_value::<Vec<String>>(list.clone()) {
                s.currency_targets = list;
            }
        }
        // Drops unknown currencies, repeats and the base itself.
        s.normalize();
    });
    if autostart_changed {
        crate::apply_autostart(&app);
    }
    if let Some(ws) = p.get("widgets").and_then(Value::as_object) {
        for (kind, v) in ws {
            if spec(kind).is_none() {
                continue;
            }
            if let Some(e) = v.get("enabled").and_then(Value::as_bool) {
                widgets::set_enabled(&app, kind, e);
            }
            if let Some(l) = v.get("large").and_then(Value::as_bool) {
                widgets::set_large(&app, kind, l);
            }
        }
    }
    if client_changed {
        state.spotify.poke.notify_one();
    }
    tray::refresh(&app);
    broadcast(&app);
    Ok(public_settings(&app))
}

#[tauri::command]
pub async fn search_city(state: State<'_, AppState>, q: String) -> Res<Value> {
    crate::services::search_city(&state.http, &q).await
}

#[tauri::command]
pub async fn get_weather(state: State<'_, AppState>) -> Res<Value> {
    let s = state.store.get().clone();
    crate::services::weather(&state.http, &s).await
}

#[tauri::command]
pub async fn get_claude_status(state: State<'_, AppState>) -> Res<Value> {
    crate::services::claude_status(&state.http).await
}

#[tauri::command]
pub async fn get_calendar(state: State<'_, AppState>) -> Res<Value> {
    Ok(state.calendars.upcoming(&state.store, &state.http, 7).await)
}

#[tauri::command]
pub async fn calendar_add(app: AppHandle, state: State<'_, AppState>, url: String) -> Res<Value> {
    match state.calendars.add(&state.store, &state.http, &url).await {
        Ok(()) => {
            broadcast(&app);
            Ok(json!({ "ok": true, "settings": public_settings(&app) }))
        }
        Err(e) => Ok(json!({ "error": e })),
    }
}

#[tauri::command]
pub async fn calendar_remove(app: AppHandle, state: State<'_, AppState>, index: usize) -> Res<Value> {
    state.calendars.remove(&state.store, index);
    broadcast(&app);
    Ok(public_settings(&app))
}

#[tauri::command]
pub async fn get_news(state: State<'_, AppState>) -> Res<Value> {
    let sources = state.store.get().news_sources.clone();
    Ok(state.news.headlines(&state.http, sources).await)
}

/// Switches one of the ready-made news sources on or off.
#[tauri::command]
pub async fn news_set_preset(app: AppHandle, state: State<'_, AppState>, id: String, enabled: bool) -> Res<Value> {
    let Some(p) = crate::news::PRESETS.iter().find(|p| p.id == id) else { return Err("Unknown source".into()) };
    let full = state.store.update(|s| {
        s.news_sources.retain(|x| x.url != p.url);
        if enabled {
            if s.news_sources.len() >= crate::news::MAX_SOURCES {
                return true;
            }
            s.news_sources.push(NewsSource { url: p.url.into(), name: p.name.into() });
        }
        false
    });
    broadcast(&app);
    if full {
        return Err(format!("You can pick up to {} sources.", crate::news::MAX_SOURCES));
    }
    Ok(public_settings(&app))
}

/// Adds your own news site by its RSS/Atom link.
#[tauri::command]
pub async fn news_add(app: AppHandle, state: State<'_, AppState>, url: String) -> Res<Value> {
    let url = match crate::news::normalize_url(&url) {
        Ok(u) => u,
        Err(e) => return Ok(json!({ "error": e })),
    };
    {
        let s = state.store.get();
        if s.news_sources.iter().any(|x| x.url == url) {
            return Ok(json!({ "error": "That source is already added." }));
        }
        if s.news_sources.len() >= crate::news::MAX_SOURCES {
            return Ok(json!({ "error": format!("You can pick up to {} sources.", crate::news::MAX_SOURCES) }));
        }
    }
    match state.news.probe(&state.http, &url).await {
        Ok(name) => {
            let name: String = name.chars().take(60).collect();
            state.store.update(|s| {
                if !s.news_sources.iter().any(|x| x.url == url) {
                    s.news_sources.push(NewsSource { url, name });
                }
            });
            broadcast(&app);
            Ok(json!({ "ok": true, "settings": public_settings(&app) }))
        }
        Err(e) => Ok(json!({ "error": e })),
    }
}

#[tauri::command]
pub async fn news_remove(app: AppHandle, state: State<'_, AppState>, url: String) -> Res<Value> {
    state.store.update(|s| s.news_sources.retain(|x| x.url != url));
    broadcast(&app);
    Ok(public_settings(&app))
}

#[tauri::command]
pub async fn spotify_connect(app: AppHandle, state: State<'_, AppState>) -> Res<Value> {
    let r = state.spotify.connect(&app, &state.store, &state.http).await;
    state.spotify.poke.notify_one();
    broadcast(&app);
    Ok(match r {
        Ok(()) => json!({ "ok": true }),
        Err(e) => json!({ "error": e }),
    })
}

#[tauri::command]
pub async fn spotify_disconnect(app: AppHandle, state: State<'_, AppState>) -> Res<Value> {
    crate::spotify::disconnect(&state.store);
    state.spotify.poke.notify_one();
    broadcast(&app);
    Ok(public_settings(&app))
}

#[tauri::command]
pub async fn spotify_state(state: State<'_, AppState>) -> Res<Value> {
    Ok(state.spotify.last.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or(Value::Null))
}

#[tauri::command]
pub async fn spotify_control(app: AppHandle, state: State<'_, AppState>, action: String) -> Res<Value> {
    let r = state.spotify.control(&state.store, &state.http, &action).await;
    // Ask Spotify again shortly, so the widget shows the change.
    let h = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(350)).await;
        app_state(&h).spotify.poke.notify_one();
    });
    Ok(r)
}

const PHOTO_TYPES: [&str; 7] = ["jpg", "jpeg", "png", "gif", "webp", "bmp", "avif"];

/// True only for a file directly inside the app's own photos folder. (Checked on the real,
/// resolved path, so a tampered settings file can't trick the app into deleting other files
/// with tricks like "photos\..\..\Documents\file".)
pub fn is_our_photo(photos_dir: &std::path::Path, p: &std::path::Path) -> bool {
    match (p.canonicalize(), photos_dir.canonicalize()) {
        (Ok(file), Ok(dir)) => file.parent() == Some(dir.as_path()) && file.is_file(),
        _ => false,
    }
}

fn clear_photo_files(state: &AppState) {
    for old in state.store.get().photos.iter() {
        let p = std::path::Path::new(old);
        if is_our_photo(&state.photos_dir, p) {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// Opens the "choose pictures" window and copies the chosen pictures into the app's folder.
pub async fn pick_photos(app: &AppHandle) -> Value {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Choose photos for your photo widget")
        .add_filter("Pictures", &PHOTO_TYPES);
    // Show the dialog on top of the settings window (or the photo widget).
    if let Some(w) = app.get_webview_window("settings").or_else(|| app.get_webview_window(&widgets::label("photo"))) {
        dialog = dialog.set_parent(&w);
    }
    dialog.pick_files(move |files| {
        let _ = tx.send(files);
    });
    let files = rx.await.ok().flatten().unwrap_or_default();
    let paths: Vec<std::path::PathBuf> = files.into_iter().filter_map(|f| f.into_path().ok()).collect();
    if paths.is_empty() {
        return public_settings(app);
    }
    let state = app_state(app);
    if std::fs::create_dir_all(&state.photos_dir).is_err() {
        return public_settings(app);
    }
    let stamp = chrono::Utc::now().timestamp_millis();
    let mut copied = Vec::new();
    for (i, src) in paths.iter().enumerate() {
        let ext = src.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if !PHOTO_TYPES.contains(&ext.as_str()) {
            continue;
        }
        let dest = state.photos_dir.join(format!("{stamp}-{i}.{ext}"));
        if std::fs::copy(src, &dest).is_ok() {
            copied.push(dest.to_string_lossy().into_owned());
        }
    }
    if copied.is_empty() {
        return public_settings(app);
    }
    // Copy first, then delete the old ones (so a failed copy never leaves you with nothing).
    clear_photo_files(&state);
    state.store.update(|s| s.photos = copied);
    if !state.store.get().widget("photo").enabled {
        widgets::set_enabled(app, "photo", true);
    }
    broadcast(app);
    public_settings(app)
}

#[tauri::command]
pub async fn choose_photos(app: AppHandle) -> Res<Value> {
    Ok(pick_photos(&app).await)
}

#[tauri::command]
pub async fn clear_photos(app: AppHandle, state: State<'_, AppState>) -> Res<Value> {
    clear_photo_files(&state);
    state.store.update(|s| s.photos.clear());
    broadcast(&app);
    Ok(public_settings(&app))
}

#[tauri::command]
pub async fn open_settings(app: AppHandle) {
    crate::open_settings(&app);
}

#[tauri::command]
pub async fn open_external(app: AppHandle, url: String) -> Res<()> {
    let ok = url::Url::parse(&url).map(|u| u.scheme() == "https" || u.scheme() == "http").unwrap_or(false);
    if !ok {
        return Err("Only web links can be opened.".into());
    }
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn show_widget_menu(app: AppHandle, window: WebviewWindow) -> Res<()> {
    let Some(kind) = widgets::kind_of(window.label()) else { return Ok(()) };
    widgets::show_menu(&app, &window, kind).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_battery() -> Value {
    crate::system::battery()
}

#[tauri::command]
pub async fn get_system_stats(state: State<'_, AppState>) -> Res<Value> {
    let mut s = state.sampler.lock().unwrap_or_else(|e| e.into_inner());
    Ok(s.get_or_insert_with(crate::system::Sampler::new).sample())
}

/// Only the widget a piece of personal data belongs to may read or change it.
fn only(window: &WebviewWindow, kind: &str) -> Res<()> {
    if window.label() == widgets::label(kind) {
        Ok(())
    } else {
        Err("Not allowed".into())
    }
}

#[tauri::command]
pub async fn get_notes(window: WebviewWindow, state: State<'_, AppState>) -> Res<String> {
    only(&window, "notes")?;
    Ok(crate::extras::notes(&state.store))
}

#[tauri::command]
pub async fn save_notes(window: WebviewWindow, state: State<'_, AppState>, text: String) -> Res<String> {
    only(&window, "notes")?;
    crate::extras::save_notes(&state.store, &text)
}

#[tauri::command]
pub async fn get_todos(window: WebviewWindow, state: State<'_, AppState>) -> Res<Vec<crate::extras::Todo>> {
    only(&window, "todo")?;
    Ok(crate::extras::todos(&state.store))
}

#[tauri::command]
pub async fn save_todos(
    window: WebviewWindow,
    state: State<'_, AppState>,
    todos: Vec<crate::extras::Todo>,
) -> Res<Vec<crate::extras::Todo>> {
    only(&window, "todo")?;
    crate::extras::save_todos(&state.store, todos)
}

#[tauri::command]
pub async fn get_sun_air(state: State<'_, AppState>) -> Res<Value> {
    let s = state.store.get().clone();
    crate::extras::sun_air(&state.http, &s).await
}

#[tauri::command]
pub async fn get_rates(state: State<'_, AppState>) -> Res<Value> {
    let s = state.store.get().clone();
    crate::extras::rates(&state.http, &s).await
}

#[tauri::command]
pub async fn get_notion(state: State<'_, AppState>) -> Res<Value> {
    state.notion.items(&state.store, &state.http).await
}

#[tauri::command]
pub async fn notion_set_done(window: WebviewWindow, state: State<'_, AppState>, id: String, done: bool) -> Res<()> {
    only(&window, "notion")?;
    state.notion.set_done(&state.store, &state.http, &id, done).await
}

#[tauri::command]
pub async fn notion_connect(app: AppHandle, state: State<'_, AppState>, token: String, link: String) -> Res<Value> {
    match crate::notion::connect(&state.http, &token, &link).await {
        Ok(setup) => {
            crate::notion::save(&state.store, Some(&setup))?;
            broadcast(&app);
            let _ = app.emit("refresh", "notion");
            Ok(json!({ "ok": true, "settings": public_settings(&app) }))
        }
        Err(e) => Ok(json!({ "error": e })),
    }
}

#[tauri::command]
pub async fn notion_disconnect(app: AppHandle, state: State<'_, AppState>) -> Res<Value> {
    crate::notion::save(&state.store, None)?;
    broadcast(&app);
    let _ = app.emit("refresh", "notion");
    Ok(public_settings(&app))
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> Value {
    serde_json::to_value(crate::updater::check(&app).await).unwrap_or(Value::Null)
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> Value {
    match crate::updater::install(&app).await {
        Ok(()) => json!({ "ok": true }),
        Err(e) => json!({ "error": e }),
    }
}
