//! The data behind the newer widgets: Notes, To-Do, Countdown, Sun & Air and Currency.
//! (Timer and Month need nothing from here; they run entirely in their page.)
//!
//! Notes and to-dos are personal, so they are saved encrypted (like calendar links),
//! and only the Notes widget can read the notes and only the To-Do widget the to-dos.

use crate::store::{Countdown, Settings, Store};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const MAX_NOTE_CHARS: usize = 5000;
pub const MAX_TODOS: usize = 30;
pub const MAX_TODO_CHARS: usize = 120;
pub const MAX_COUNTDOWNS: usize = 3;
pub const MAX_CURRENCY_TARGETS: usize = 3;

/// The currencies the free exchange-rate service (Frankfurter, which uses the European
/// Central Bank's daily rates) knows about.
pub const CURRENCIES: [(&str, &str); 31] = [
    ("AUD", "Australian dollar"),
    ("BGN", "Bulgarian lev"),
    ("BRL", "Brazilian real"),
    ("CAD", "Canadian dollar"),
    ("CHF", "Swiss franc"),
    ("CNY", "Chinese yuan"),
    ("CZK", "Czech koruna"),
    ("DKK", "Danish krone"),
    ("EUR", "Euro"),
    ("GBP", "British pound"),
    ("HKD", "Hong Kong dollar"),
    ("HUF", "Hungarian forint"),
    ("IDR", "Indonesian rupiah"),
    ("ILS", "Israeli shekel"),
    ("INR", "Indian rupee"),
    ("ISK", "Icelandic króna"),
    ("JPY", "Japanese yen"),
    ("KRW", "South Korean won"),
    ("MXN", "Mexican peso"),
    ("MYR", "Malaysian ringgit"),
    ("NOK", "Norwegian krone"),
    ("NZD", "New Zealand dollar"),
    ("PHP", "Philippine peso"),
    ("PLN", "Polish złoty"),
    ("RON", "Romanian leu"),
    ("SEK", "Swedish krona"),
    ("SGD", "Singapore dollar"),
    ("THB", "Thai baht"),
    ("TRY", "Turkish lira"),
    ("USD", "US dollar"),
    ("ZAR", "South African rand"),
];

pub fn is_currency(code: &str) -> bool {
    CURRENCIES.iter().any(|(c, _)| *c == code)
}

// ---------- Notes and to-dos ----------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Todo {
    pub text: String,
    #[serde(default)]
    pub done: bool,
}

/// Trims what a page sent to safe sizes: no control characters except new lines and tabs.
pub fn clean_note(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .take(MAX_NOTE_CHARS)
        .collect()
}

pub fn clean_todos(list: Vec<Todo>) -> Vec<Todo> {
    list.into_iter()
        .map(|t| Todo {
            text: t.text.chars().filter(|c| !c.is_control()).take(MAX_TODO_CHARS).collect::<String>().trim().to_string(),
            done: t.done,
        })
        .filter(|t| !t.text.is_empty())
        .take(MAX_TODOS)
        .collect()
}

pub fn notes(store: &Store) -> String {
    crate::secret::decrypt::<String>(store.get().notes.as_deref()).unwrap_or_default()
}

pub fn save_notes(store: &Store, text: &str) -> Result<String, String> {
    let text = clean_note(text);
    let enc = if text.is_empty() {
        None
    } else {
        Some(crate::secret::encrypt(&text).ok_or("Could not save the note")?)
    };
    store.update(|s| s.notes = enc);
    Ok(text)
}

pub fn todos(store: &Store) -> Vec<Todo> {
    crate::secret::decrypt::<Vec<Todo>>(store.get().todos.as_deref()).unwrap_or_default()
}

pub fn save_todos(store: &Store, list: Vec<Todo>) -> Result<Vec<Todo>, String> {
    let list = clean_todos(list);
    let enc = if list.is_empty() {
        None
    } else {
        Some(crate::secret::encrypt(&list).ok_or("Could not save the list")?)
    };
    store.update(|s| s.todos = enc);
    Ok(list)
}

// ---------- Countdowns ----------

/// Checks a list of countdowns from the Settings page. Bad ones are dropped.
pub fn clean_countdowns(list: Vec<Countdown>) -> Vec<Countdown> {
    list.into_iter()
        .filter_map(|c| {
            let name: String = c.name.chars().filter(|c| !c.is_control()).take(40).collect::<String>().trim().to_string();
            let date = chrono::NaiveDate::parse_from_str(c.date.trim(), "%Y-%m-%d").ok()?;
            // Years outside this range are almost certainly typos.
            if name.is_empty() || !(1900..=2200).contains(&chrono::Datelike::year(&date)) {
                return None;
            }
            Some(Countdown { name, date: date.format("%Y-%m-%d").to_string(), yearly: c.yearly })
        })
        .take(MAX_COUNTDOWNS)
        .collect()
}

// ---------- Sun & Air ----------

pub fn aqi_label(aqi: f64) -> &'static str {
    match aqi {
        a if a <= 50.0 => "Good",
        a if a <= 100.0 => "Moderate",
        a if a <= 150.0 => "Unhealthy for some",
        a if a <= 200.0 => "Unhealthy",
        a if a <= 300.0 => "Very unhealthy",
        _ => "Hazardous",
    }
}

pub fn uv_label(uv: f64) -> &'static str {
    match uv {
        u if u < 3.0 => "Low",
        u if u < 6.0 => "Moderate",
        u if u < 8.0 => "High",
        u if u < 11.0 => "Very high",
        _ => "Extreme",
    }
}

/// Sunrise, sunset, UV and air quality for the city chosen in Settings (Open-Meteo, free, no key).
pub async fn sun_air(client: &reqwest::Client, s: &Settings) -> Result<Value, String> {
    let Some(city) = &s.city else {
        return Ok(json!({ "needsCity": true }));
    };
    let lat = city.latitude.to_string();
    let lon = city.longitude.to_string();
    let mut sun = url::Url::parse("https://api.open-meteo.com/v1/forecast").unwrap();
    sun.query_pairs_mut()
        .append_pair("latitude", &lat)
        .append_pair("longitude", &lon)
        .append_pair("current", "uv_index,is_day")
        .append_pair("daily", "sunrise,sunset,uv_index_max,daylight_duration")
        .append_pair("timezone", "auto")
        .append_pair("forecast_days", "2");
    let mut air = url::Url::parse("https://air-quality-api.open-meteo.com/v1/air-quality").unwrap();
    air.query_pairs_mut()
        .append_pair("latitude", &lat)
        .append_pair("longitude", &lon)
        .append_pair("current", "us_aqi,pm2_5")
        .append_pair("timezone", "auto");
    let (sun, air) = tokio::join!(
        crate::http::get_json(client, sun.as_str(), "Weather service"),
        crate::http::get_json(client, air.as_str(), "Air quality service"),
    );
    let sun = sun?;
    let d = &sun["daily"];
    let first = |k: &str| d[k][0].clone();
    if !first("sunrise").is_string() || !first("sunset").is_string() {
        return Err("Weather service sent an answer the app couldn't read".into());
    }
    let uv = sun["current"]["uv_index"].as_f64();
    let uv_max = d["uv_index_max"][0].as_f64();
    // Air quality is a bonus: if that service is down, still show the sun.
    let aqi = air.ok().and_then(|a| a["current"]["us_aqi"].as_f64().map(|v| (v, a["current"]["pm2_5"].as_f64())));
    Ok(json!({
        "city": city.name,
        // Local times like "2026-12-08T07:05" in the city's own time zone.
        "sunrise": first("sunrise"),
        "sunset": first("sunset"),
        "sunriseTomorrow": d["sunrise"][1],
        "daylight": first("daylight_duration"),
        "utcOffset": sun["utc_offset_seconds"],
        "isDay": sun["current"]["is_day"],
        "uv": uv,
        "uvMax": uv_max,
        "uvLabel": uv.or(uv_max).map(uv_label),
        "aqi": aqi.map(|a| a.0.round()),
        "aqiLabel": aqi.map(|a| aqi_label(a.0)),
        "pm25": aqi.and_then(|a| a.1),
    }))
}

// ---------- Currency ----------

pub async fn rates(client: &reqwest::Client, s: &Settings) -> Result<Value, String> {
    let base = s.currency_base.clone();
    let targets: Vec<String> = s.currency_targets.iter().filter(|t| **t != base).cloned().collect();
    if targets.is_empty() {
        return Ok(json!({ "base": base, "rates": {}, "needsSetup": true }));
    }
    let mut url = url::Url::parse("https://api.frankfurter.dev/v1/latest").unwrap();
    url.query_pairs_mut().append_pair("base", &base).append_pair("symbols", &targets.join(","));
    let j = crate::http::get_json(client, url.as_str(), "Exchange rate service").await?;
    let Some(r) = j["rates"].as_object() else {
        return Err("Exchange rate service sent an answer the app couldn't read".into());
    };
    let rates: serde_json::Map<String, Value> = targets
        .iter()
        .filter_map(|t| r.get(t).and_then(Value::as_f64).filter(|v| v.is_finite() && *v > 0.0).map(|v| (t.clone(), json!(v))))
        .collect();
    Ok(json!({ "base": base, "targets": targets, "rates": rates, "date": j["date"] }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_are_cleaned() {
        assert_eq!(clean_note("hi\u{0}\u{7}\nthere\t!"), "hi\nthere\t!");
        assert_eq!(clean_note(&"x".repeat(9000)).chars().count(), MAX_NOTE_CHARS);
    }

    #[test]
    fn todos_are_cleaned() {
        let mut list: Vec<Todo> = (0..50).map(|i| Todo { text: format!(" item {i}\u{1b} "), done: i % 2 == 0 }).collect();
        list.insert(0, Todo { text: "   ".into(), done: false });
        list.insert(1, Todo { text: "y".repeat(500), done: false });
        let c = clean_todos(list);
        assert_eq!(c.len(), MAX_TODOS);
        assert_eq!(c[0].text.chars().count(), MAX_TODO_CHARS);
        assert_eq!(c[1].text, "item 0");
        assert!(c[1].done);
    }

    #[test]
    fn notes_and_todos_are_saved_encrypted() {
        let dir = std::env::temp_dir().join(format!("dw-extras-{}", std::process::id()));
        let (store, _) = Store::load(dir.join("settings.json"));
        save_notes(&store, "my secret plan").unwrap();
        save_todos(&store, vec![Todo { text: "buy milk".into(), done: false }]).unwrap();
        assert_eq!(notes(&store), "my secret plan");
        assert_eq!(todos(&store)[0].text, "buy milk");
        // The pages never see these through the normal settings.
        assert!(store.get().notes.as_deref().unwrap().starts_with("dpapi:") || cfg!(not(windows)));
        save_notes(&store, "").unwrap();
        assert!(store.get().notes.is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn countdowns_are_checked() {
        let c = clean_countdowns(vec![
            Countdown { name: "Birthday".into(), yearly: false, date: "2027-03-14".into() },
            Countdown { name: "".into(), yearly: false, date: "2027-03-14".into() },
            Countdown { name: "Bad".into(), yearly: false, date: "14/03/2027".into() },
            Countdown { name: "Typo".into(), yearly: false, date: "20270-03-14".into() },
            Countdown { name: "Trip".into(), yearly: false, date: "2027-07-01".into() },
            Countdown { name: "A".into(), yearly: false, date: "2027-08-01".into() },
            Countdown { name: "B".into(), yearly: false, date: "2027-09-01".into() },
        ]);
        assert_eq!(c.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Birthday", "Trip", "A"]);
    }

    #[test]
    fn labels() {
        assert_eq!(aqi_label(12.0), "Good");
        assert_eq!(aqi_label(160.0), "Unhealthy");
        assert_eq!(uv_label(0.0), "Low");
        assert_eq!(uv_label(7.5), "High");
        assert!(is_currency("USD") && !is_currency("usd") && !is_currency("XYZ"));
    }

    #[tokio::test]
    #[ignore]
    async fn online_sun_air_and_rates_work() {
        let c = crate::http::client();
        let mut s = Settings::default();
        s.city = serde_json::from_value(json!({ "name": "Chicago", "latitude": 41.85, "longitude": -87.65 })).ok();
        let v = sun_air(&c, &s).await.unwrap();
        assert!(v["sunrise"].as_str().unwrap().contains('T'), "{v}");
        assert!(v["aqi"].is_number(), "air quality missing: {v}");
        let r = rates(&c, &s).await.unwrap();
        assert_eq!(r["rates"].as_object().unwrap().len(), s.currency_targets.len(), "{r}");
    }
}
