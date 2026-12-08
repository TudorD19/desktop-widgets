//! Calendar widget: reads your Google Calendar (or any calendar) through its private
//! iCal address. No Google sign-in or developer setup is needed. The links are
//! stored encrypted and are never sent to the widget pages.

use crate::store::Store;
use chrono::{Duration, Local, NaiveTime};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;

const COLORS: [&str; 8] = ["#ff453a", "#0a84ff", "#30d158", "#ff9f0a", "#bf5af2", "#64d2ff", "#ffd60a", "#ff375f"];
pub const MAX_CALENDARS: usize = 12;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cal {
    pub url: String,
    pub name: String,
    pub color: String,
}

#[derive(Default)]
pub struct Calendars {
    /// url -> last downloaded copy (used when the internet drops).
    cache: Mutex<HashMap<String, std::sync::Arc<crate::ics::Calendar>>>,
}

pub fn list(store: &Store) -> Vec<Cal> {
    crate::secret::decrypt(store.get().calendars.as_deref()).unwrap_or_default()
}

/// Saves the list encrypted. If encryption fails, the saved list is left as it was:
/// it is never cleared, and the links are never written in plain text.
fn save_list(store: &Store, items: &[Cal]) -> Result<(), String> {
    let enc = if items.is_empty() {
        None
    } else {
        Some(crate::secret::encrypt(&items).ok_or("Could not save the calendar list")?)
    };
    store.update(|s| s.calendars = enc);
    Ok(())
}

/// What the settings page sees: names and colors only, never the secret links.
pub fn public_list(store: &Store) -> Value {
    Value::Array(list(store).into_iter().map(|c| json!({ "name": c.name, "color": c.color })).collect())
}

pub fn normalize_url(raw: &str) -> Result<String, String> {
    let mut s = raw.trim().to_string();
    if let Some(rest) = s.strip_prefix("webcal://") {
        s = format!("https://{rest}");
    }
    let u = url::Url::parse(&s).map_err(|_| "That doesn't look like a link. Copy the whole address.".to_string())?;
    if u.scheme() != "https" {
        return Err("The link should start with https://".into());
    }
    if !crate::http::is_public_url(&u) {
        return Err("That link points to this computer or your home network, which isn't allowed.".into());
    }
    Ok(u.to_string())
}

impl Calendars {
    async fn download(&self, client: &reqwest::Client, url: &str) -> Result<std::sync::Arc<crate::ics::Calendar>, String> {
        let r = client
            .get(url)
            .header("Accept", "text/calendar")
            .send()
            .await
            .map_err(|e| crate::http::friendly(&e))?;
        let status = r.status().as_u16();
        if status == 404 || status == 403 || status == 401 {
            return Err("Google says this link is not valid anymore. Copy the secret address again.".into());
        }
        if !r.status().is_success() {
            return Err(format!("Calendar error {status}"));
        }
        let bytes = crate::http::read_limited(r, 30 * 1024 * 1024).await?;
        let text = String::from_utf8_lossy(&bytes);
        let cal = crate::ics::parse(&text)
            .map_err(|_| "That link isn't a calendar. Use the \"Secret address in iCal format\".".to_string())?;
        let cal = std::sync::Arc::new(cal);
        self.cache.lock().unwrap_or_else(|e| e.into_inner()).insert(url.to_string(), cal.clone());
        Ok(cal)
    }

    pub async fn add(&self, store: &Store, client: &reqwest::Client, raw: &str) -> Result<(), String> {
        let url = normalize_url(raw)?;
        let items = list(store);
        if items.iter().any(|c| c.url == url) {
            return Err("That calendar is already added.".into());
        }
        if items.len() >= MAX_CALENDARS {
            return Err(format!("You can add up to {MAX_CALENDARS} calendars."));
        }
        let cal = self.download(client, &url).await?;
        // Read the list again in case it changed while downloading.
        let mut items = list(store);
        if items.iter().any(|c| c.url == url) {
            return Err("That calendar is already added.".into());
        }
        // Pick a color that isn't used yet (so removing one doesn't cause two of the same color).
        let color = COLORS
            .iter()
            .find(|c| !items.iter().any(|i| i.color == **c))
            .unwrap_or(&COLORS[items.len() % COLORS.len()]);
        items.push(Cal { url, name: cal.name.clone().unwrap_or_else(|| "Calendar".into()), color: color.to_string() });
        save_list(store, &items)
    }

    pub fn remove(&self, store: &Store, index: usize) -> Result<(), String> {
        let mut items = list(store);
        if index < items.len() {
            let removed = items.remove(index);
            save_list(store, &items)?;
            self.cache.lock().unwrap_or_else(|e| e.into_inner()).remove(&removed.url);
        }
        Ok(())
    }

    /// Events from today through the next `days` days.
    pub async fn upcoming(&self, store: &Store, client: &reqwest::Client, days: i64) -> Value {
        let cals = list(store);
        if cals.is_empty() {
            return json!({ "needsSetup": true });
        }
        let today = Local::now().date_naive();
        let from = local_midnight(today);
        let to = local_midnight(today + Duration::days(days));
        let now = chrono::Utc::now().timestamp_millis();

        let jobs = cals.iter().map(|cal| async move {
            match self.download(client, &cal.url).await {
                Ok(c) => Ok((cal, c)),
                Err(e) => {
                    let cached = self.cache.lock().unwrap_or_else(|e| e.into_inner()).get(&cal.url).cloned();
                    cached.map(|c| (cal, c)).ok_or_else(|| format!("{}: {e}", cal.name))
                }
            }
        });
        let results = futures_util::future::join_all(jobs).await;

        let mut events = Vec::new();
        let mut errors = Vec::new();
        for r in results {
            match r {
                Ok((cal, parsed)) => {
                    for o in parsed.occurrences(from, to) {
                        // Drop timed events that already finished.
                        let keep = if o.all_day { o.end > from } else { o.end > now };
                        if keep {
                            events.push(json!({
                                "title": o.title,
                                "location": o.location,
                                "start": o.start,
                                "end": o.end,
                                "allDay": o.all_day,
                                "color": cal.color,
                                "calendar": cal.name,
                            }));
                        }
                    }
                }
                Err(e) => errors.push(e),
            }
        }
        // Earliest first; on the same start, all-day events go first.
        events.sort_by(|a, b| {
            a["start"].as_i64().cmp(&b["start"].as_i64()).then(b["allDay"].as_bool().cmp(&a["allDay"].as_bool()))
        });
        json!({ "events": events, "errors": errors, "checkedAt": now })
    }
}

/// Local midnight at the start of `d`, in milliseconds.
pub fn local_midnight(d: chrono::NaiveDate) -> i64 {
    use chrono::TimeZone;
    let n = d.and_time(NaiveTime::MIN);
    match Local.from_local_datetime(&n) {
        chrono::LocalResult::Single(t) | chrono::LocalResult::Ambiguous(t, _) => t.timestamp_millis(),
        chrono::LocalResult::None => Local
            .from_local_datetime(&(n + Duration::hours(1)))
            .earliest()
            .map(|t| t.timestamp_millis())
            .unwrap_or_else(|| n.and_utc().timestamp_millis()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls() {
        assert_eq!(normalize_url("webcal://example.com/a.ics").unwrap(), "https://example.com/a.ics");
        assert!(normalize_url("http://example.com/a.ics").is_err());
        assert!(normalize_url("not a link").is_err());
        assert!(normalize_url("https://127.0.0.1/a.ics").is_err());
    }
}
