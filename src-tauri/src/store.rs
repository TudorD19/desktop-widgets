//! The settings file: everything the app remembers is saved as JSON in
//! `%APPDATA%\com.desktopwidgets.app\settings.json`.
//!
//! The field names match the old Electron app's settings file, so settings can be
//! imported from it (see `migrate.rs`).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// Every widget the app knows about, in the order they appear in menus.
pub const WIDGET_KINDS: [&str; 17] = [
    "spotify", "weather", "battery", "photo", "claude", "calendar", "news", "clock", "system", "notes", "todo",
    "timer", "month", "countdown", "sunair", "currency", "notion",
];

/// Widgets added in version 2.0. They start switched off so nobody's desktop suddenly
/// fills up; turn them on in Settings or the tray menu.
pub const OFF_BY_DEFAULT: [&str; 8] = ["notes", "todo", "timer", "month", "countdown", "sunair", "currency", "notion"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct City {
    pub name: String,
    #[serde(default)]
    pub region: String,
    pub latitude: f64,
    pub longitude: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Pos {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct WidgetState {
    pub enabled: bool,
    /// Top-left corner in logical pixels (the same units the old app used).
    pub bounds: Option<Pos>,
    pub large: bool,
}

impl Default for WidgetState {
    fn default() -> Self {
        Self { enabled: true, bounds: None, large: false }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NewsSource {
    pub url: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ClockCity {
    pub name: String,
    pub timezone: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Countdown {
    pub name: String,
    /// "YYYY-MM-DD"
    pub date: String,
    /// Birthdays and holidays: once the date passes, count down to the same day next year.
    #[serde(default)]
    pub yearly: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// "fahrenheit" or "celsius"
    pub units: String,
    pub city: Option<City>,
    pub spotify_client_id: String,
    /// Encrypted (see secret.rs).
    pub spotify_tokens: Option<String>,
    /// Encrypted list of private calendar (iCal) links.
    pub calendars: Option<String>,
    /// File paths inside the app's own `photos` folder.
    pub photos: Vec<String>,
    /// Seconds between photos when there is more than one.
    pub photo_interval: u32,
    pub start_with_windows: bool,
    /// true = widgets can't be dragged.
    pub locked: bool,
    pub news_sources: Vec<NewsSource>,
    pub clock_cities: Vec<ClockCity>,
    pub clock24h: bool,
    /// Encrypted text of the Notes widget.
    pub notes: Option<String>,
    /// Encrypted list for the To-Do widget.
    pub todos: Option<String>,
    pub countdowns: Vec<Countdown>,
    /// Encrypted Notion key and database (see notion.rs).
    pub notion: Option<String>,
    pub currency_base: String,
    pub currency_targets: Vec<String>,
    pub widgets: BTreeMap<String, WidgetState>,
    /// Set once settings were imported from the old Electron app (or there was nothing to import).
    pub migrated: bool,
}

impl Default for Settings {
    fn default() -> Self {
        let mut s = Self {
            units: "fahrenheit".into(),
            city: None,
            spotify_client_id: String::new(),
            spotify_tokens: None,
            calendars: None,
            photos: Vec::new(),
            photo_interval: 15,
            start_with_windows: false,
            locked: false,
            news_sources: vec![NewsSource {
                url: crate::news::PRESETS[0].url.into(),
                name: crate::news::PRESETS[0].name.into(),
            }],
            clock_cities: Vec::new(),
            clock24h: false,
            notes: None,
            todos: None,
            countdowns: Vec::new(),
            notion: None,
            currency_base: "USD".into(),
            currency_targets: vec!["EUR".into(), "GBP".into(), "JPY".into()],
            widgets: BTreeMap::new(),
            migrated: false,
        };
        s.normalize();
        s
    }
}

pub const PHOTO_INTERVALS: [u32; 6] = [10, 15, 30, 60, 300, 1800];

impl Settings {
    /// Fixes anything missing or out of range (for example after loading an older or hand-edited file).
    pub fn normalize(&mut self) {
        for kind in WIDGET_KINDS {
            self.widgets
                .entry(kind.to_string())
                .or_insert_with(|| WidgetState { enabled: !OFF_BY_DEFAULT.contains(&kind), ..Default::default() });
        }
        self.widgets.retain(|k, _| WIDGET_KINDS.contains(&k.as_str()));
        if self.units != "celsius" && self.units != "fahrenheit" {
            self.units = "fahrenheit".into();
        }
        if !PHOTO_INTERVALS.contains(&self.photo_interval) {
            self.photo_interval = 15;
        }
        self.clock_cities.retain(|c| c.timezone.parse::<chrono_tz::Tz>().is_ok());
        self.clock_cities.truncate(crate::MAX_CLOCK_CITIES);
        self.countdowns = crate::extras::clean_countdowns(std::mem::take(&mut self.countdowns));
        if !crate::extras::is_currency(&self.currency_base) {
            self.currency_base = "USD".into();
        }
        let mut seen = std::collections::HashSet::new();
        let base = self.currency_base.clone();
        self.currency_targets.retain(|c| crate::extras::is_currency(c) && *c != base && seen.insert(c.clone()));
        self.currency_targets.truncate(crate::extras::MAX_CURRENCY_TARGETS);
        let mut seen = std::collections::HashSet::new();
        self.news_sources.retain(|s| seen.insert(s.url.clone()));
        for w in self.widgets.values_mut() {
            if let Some(b) = w.bounds {
                if !b.x.is_finite() || !b.y.is_finite() {
                    w.bounds = None;
                }
            }
        }
    }

    pub fn widget(&self, kind: &str) -> WidgetState {
        self.widgets.get(kind).cloned().unwrap_or_default()
    }

    pub fn widget_mut(&mut self, kind: &str) -> &mut WidgetState {
        self.widgets.entry(kind.to_string()).or_default()
    }
}

/// Holds the settings in memory and writes them to disk shortly after each change.
pub struct Store {
    path: PathBuf,
    data: Mutex<Settings>,
    dirty: Arc<AtomicBool>,
    /// Serializes writes so two threads never write the file at the same time.
    write_lock: Mutex<()>,
}

impl Store {
    /// Loads the settings file. Returns the store and whether a file already existed.
    pub fn load(path: PathBuf) -> (Self, bool) {
        let (data, existed) = match std::fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<Settings>(&text) {
                Ok(mut s) => {
                    s.normalize();
                    (s, true)
                }
                Err(e) => {
                    // Keep a copy of the broken file so nothing is silently lost.
                    eprintln!("settings.json could not be read ({e}); starting fresh");
                    let _ = std::fs::copy(&path, path.with_extension("json.broken"));
                    (Settings::default(), true)
                }
            },
            Err(_) => (Settings::default(), false),
        };
        let store = Self {
            path,
            data: Mutex::new(data),
            dirty: Arc::new(AtomicBool::new(false)),
            write_lock: Mutex::new(()),
        };
        (store, existed)
    }

    pub fn dir(&self) -> &Path {
        self.path.parent().unwrap_or_else(|| Path::new("."))
    }

    /// Read the settings.
    pub fn get(&self) -> MutexGuard<'_, Settings> {
        self.data.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Change the settings. They are saved to disk a moment later.
    pub fn update<T>(&self, f: impl FnOnce(&mut Settings) -> T) -> T {
        let r = {
            let mut s = self.get();
            f(&mut s)
        };
        self.dirty.store(true, Ordering::SeqCst);
        r
    }

    /// Writes the file now if anything changed. Safe to call from any thread.
    pub fn flush(&self) {
        if !self.dirty.swap(false, Ordering::SeqCst) {
            return;
        }
        let _w = self.write_lock.lock().unwrap_or_else(|e| e.into_inner());
        let json = match serde_json::to_string_pretty(&*self.get()) {
            Ok(j) => j,
            Err(e) => {
                eprintln!("Could not save settings: {e}");
                return;
            }
        };
        if let Err(e) = write_atomic(&self.path, json.as_bytes()) {
            eprintln!("Could not save settings: {e}");
            self.dirty.store(true, Ordering::SeqCst); // try again next time
        }
    }

    /// Starts a background thread that saves changes every half second.
    pub fn start_autosave(self: &Arc<Self>) {
        let store = Arc::clone(self);
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(500));
            store.flush();
        });
    }
}

/// Writes to a temporary file first and then swaps it in, so a crash or power cut
/// in the middle of saving can never leave a half-written settings file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_electron_settings_load() {
        let old = r#"{
          "units": "celsius",
          "city": { "name": "Chicago", "region": "Illinois, United States", "latitude": 41.85, "longitude": -87.65 },
          "spotifyClientId": "abc",
          "spotifyTokens": "enc:AAAA",
          "calendars": null,
          "photos": ["C:\\x\\1.jpg"],
          "photoInterval": 30,
          "startWithWindows": true,
          "locked": false,
          "widgets": {
            "spotify": { "enabled": false, "bounds": { "x": 10, "y": 20 } },
            "photo": { "enabled": true, "bounds": null, "large": true }
          }
        }"#;
        let mut s: Settings = serde_json::from_str(old).unwrap();
        s.normalize();
        assert_eq!(s.units, "celsius");
        assert_eq!(s.city.as_ref().unwrap().name, "Chicago");
        assert_eq!(s.photo_interval, 30);
        assert!(!s.widget("spotify").enabled);
        assert_eq!(s.widget("spotify").bounds, Some(Pos { x: 10.0, y: 20.0 }));
        assert!(s.widget("photo").large);
        // New widgets get added and start switched on.
        assert!(s.widget("news").enabled);
        // ...but the ones added in 2.0 start off.
        assert!(!s.widget("notes").enabled && !s.widget("currency").enabled);
        assert_eq!(s.widgets.len(), WIDGET_KINDS.len());
        assert!(!s.migrated);
    }

    #[test]
    fn bad_values_are_fixed() {
        let mut s: Settings =
            serde_json::from_str(r#"{"units":"kelvin","photoInterval":7,"clockCities":[{"name":"X","timezone":"Not/AZone"}]}"#)
                .unwrap();
        s.normalize();
        assert_eq!(s.units, "fahrenheit");
        assert_eq!(s.photo_interval, 15);
        assert!(s.clock_cities.is_empty());
        let mut s: Settings =
            serde_json::from_str(r#"{"currencyBase":"BTC","currencyTargets":["EUR","EUR","USD","zzz","GBP","JPY","INR"]}"#).unwrap();
        s.normalize();
        assert_eq!(s.currency_base, "USD");
        assert_eq!(s.currency_targets, ["EUR", "GBP", "JPY"]);
    }
}
