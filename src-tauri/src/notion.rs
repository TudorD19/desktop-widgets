//! The Notion widget: shows the open items of one Notion database (a task list) and lets
//! you tick them off.
//!
//! Setup is one time: you make a free "internal integration" in Notion, share your task
//! database with it, and paste its key and the database link into Settings. The key is
//! stored encrypted (see secret.rs) and is only ever sent to api.notion.com.

use crate::store::Store;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::Mutex;

const API: &str = "https://api.notion.com/v1";
/// The Notion API version this code was written for. Notion keeps old versions working,
/// so pinning it means a change on their side can't silently break the widget.
const VERSION: &str = "2025-09-03";
pub const MAX_ITEMS: usize = 30;

/// What's saved (encrypted) after a successful setup.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Setup {
    pub token: String,
    pub database_id: String,
    pub data_source_id: String,
    /// The database's name, shown in Settings and on the widget.
    pub title: String,
    /// Names of the columns we use. Only `title_prop` is always there.
    pub title_prop: String,
    pub done: Option<Done>,
    pub date_prop: Option<String>,
}

/// How "done" is stored in this database: a checkbox column, or a Status column where
/// we know which option means finished.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Done {
    Checkbox { prop: String },
    Status { prop: String, done_option: String, done_names: Vec<String>, todo_option: Option<String> },
}

#[derive(Default)]
pub struct Notion {
    /// Pages the widget was last shown. Ticking off is only allowed for these, so even a
    /// misbehaving page can't change anything else in your Notion.
    shown: Mutex<HashSet<String>>,
}

pub fn load(store: &Store) -> Option<Setup> {
    crate::secret::decrypt(store.get().notion.as_deref())
}

pub fn is_connected(store: &Store) -> bool {
    load(store).is_some()
}

pub fn title(store: &Store) -> Option<String> {
    load(store).map(|s| s.title)
}

/// Notion keys look like `ntn_…` (or `secret_…` for older ones): letters and numbers only.
pub fn clean_token(raw: &str) -> Result<String, String> {
    let t = raw.trim();
    let ok_prefix = t.starts_with("ntn_") || t.starts_with("secret_");
    let ok_chars = t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !ok_prefix || !ok_chars || !(20..=120).contains(&t.len()) {
        return Err("That doesn't look like a Notion key. It starts with \"ntn_\" (copy the Internal Integration Secret).".into());
    }
    Ok(t.to_string())
}

/// Finds the database ID in a Notion link like
/// `https://www.notion.so/workspace/Tasks-1a2b…?v=…` (or a bare ID).
pub fn database_id(raw: &str) -> Result<String, String> {
    let raw = raw.trim();
    let bad = || "Paste the link to your Notion database (open it as a full page, then Share → Copy link).".to_string();
    let path = if raw.contains("://") {
        let u = url::Url::parse(raw).map_err(|_| bad())?;
        let host = u.host_str().unwrap_or("").to_ascii_lowercase();
        if u.scheme() != "https" || !(host == "notion.so" || host.ends_with(".notion.so") || host.ends_with(".notion.site")) {
            return Err(bad());
        }
        u.path().to_string()
    } else {
        raw.to_string()
    };
    // The ID is the last run of 32 hex digits (dashes allowed) in the path.
    let last = path.rsplit('/').find(|s| !s.is_empty()).unwrap_or("");
    let hex: String = last.chars().filter(|c| c.is_ascii_hexdigit() || *c == '-').collect();
    let digits: String = hex.chars().filter(|c| *c != '-').collect();
    if digits.len() < 32 {
        return Err(bad());
    }
    let id = &digits[digits.len() - 32..];
    Ok(format!("{}-{}-{}-{}-{}", &id[0..8], &id[8..12], &id[12..16], &id[16..20], &id[20..32]).to_ascii_lowercase())
}

/// A Notion page or data source ID as the API returns it.
fn is_id(s: &str) -> bool {
    s.len() == 36 && s.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

async fn call(client: &reqwest::Client, token: &str, method: reqwest::Method, path: &str, body: Option<Value>) -> Result<Value, String> {
    let mut req = client
        .request(method, format!("{API}{path}"))
        .bearer_auth(token)
        .header("Notion-Version", VERSION);
    if let Some(b) = body {
        req = req.json(&b);
    }
    let r = req.send().await.map_err(|e| crate::http::friendly(&e))?;
    let status = r.status().as_u16();
    let bytes = crate::http::read_limited(r, 4 * 1024 * 1024).await?;
    let j: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    match status {
        200..=299 => Ok(j),
        401 => Err("Notion didn't accept the key. Copy it again from notion.so/my-integrations.".into()),
        403 | 404 => Err(
            "Notion couldn't find that database for this key. In Notion, open the database, click ••• (top right) → Connections → add your integration."
                .into(),
        ),
        429 => Err("Notion says to slow down. It'll try again in a few minutes.".into()),
        _ => Err(format!("Notion error {status}")),
    }
}

fn plain(rich: &Value) -> String {
    rich.as_array()
        .map(|a| a.iter().filter_map(|t| t["plain_text"].as_str()).collect::<String>())
        .unwrap_or_default()
}

/// Works out which columns to use from the data source's columns ("schema").
pub fn read_schema(ds: &Value) -> Result<(String, Option<Done>, Option<String>), String> {
    let props = ds["properties"].as_object().ok_or("Notion sent an answer the app couldn't read")?;
    let mut title = None;
    let mut checkbox = None;
    let mut status = None;
    let mut date = None;
    // Prefer columns with obvious names ("Done", "Due") when there are several.
    let mut names: Vec<&String> = props.keys().collect();
    names.sort_by_key(|n| {
        let l = n.to_lowercase();
        !(l.contains("done") || l.contains("complete") || l.contains("due") || l.contains("status"))
    });
    for name in names {
        let p = &props[name];
        match p["type"].as_str() {
            Some("title") => title = Some(name.clone()),
            Some("checkbox") if checkbox.is_none() => checkbox = Some(name.clone()),
            Some("status") if status.is_none() => {
                // Status columns have groups: "To-do", "In progress", "Complete".
                let groups = p["status"]["groups"].as_array().cloned().unwrap_or_default();
                let options = p["status"]["options"].as_array().cloned().unwrap_or_default();
                let group = |want: &str| -> Vec<String> {
                    let Some(g) = groups.iter().find(|g| g["name"].as_str().map(|n| n.eq_ignore_ascii_case(want)).unwrap_or(false)) else {
                        return Vec::new();
                    };
                    let ids: Vec<&str> = g["option_ids"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
                    options
                        .iter()
                        .filter(|o| o["id"].as_str().map(|id| ids.contains(&id)).unwrap_or(false))
                        .filter_map(|o| o["name"].as_str().map(String::from))
                        .collect()
                };
                let done_names = group("complete");
                if let Some(first) = done_names.first() {
                    status = Some(Done::Status {
                        prop: name.clone(),
                        done_option: first.clone(),
                        todo_option: group("to-do").into_iter().next(),
                        done_names: done_names.clone(),
                    });
                }
            }
            Some("date") if date.is_none() => date = Some(name.clone()),
            _ => {}
        }
    }
    let title = title.ok_or("That database has no title column.")?;
    let done = checkbox.map(|prop| Done::Checkbox { prop }).or(status);
    Ok((title, done, date))
}

/// Checks the key and link with Notion and returns what to save.
pub async fn connect(client: &reqwest::Client, token: &str, link: &str) -> Result<Setup, String> {
    let token = clean_token(token)?;
    let db_id = database_id(link)?;
    let db = call(client, &token, reqwest::Method::GET, &format!("/databases/{db_id}"), None).await?;
    let ds_id = db["data_sources"][0]["id"].as_str().filter(|s| is_id(s)).ok_or("That link isn't a Notion database.")?.to_string();
    let ds = call(client, &token, reqwest::Method::GET, &format!("/data_sources/{ds_id}"), None).await?;
    let (title_prop, done, date_prop) = read_schema(&ds)?;
    let mut title = plain(&db["title"]);
    if title.trim().is_empty() {
        title = "Notion".into();
    }
    Ok(Setup {
        token,
        database_id: db_id,
        data_source_id: ds_id,
        title: title.chars().take(60).collect(),
        title_prop,
        done,
        date_prop,
    })
}

pub fn save(store: &Store, setup: Option<&Setup>) -> Result<(), String> {
    let enc = match setup {
        Some(s) => Some(crate::secret::encrypt(s).ok_or("Could not save the Notion key")?),
        None => None,
    };
    store.update(|s| s.notion = enc);
    Ok(())
}

fn is_done(page: &Value, done: &Option<Done>) -> bool {
    let props = &page["properties"];
    match done {
        Some(Done::Checkbox { prop }) => props[prop]["checkbox"].as_bool().unwrap_or(false),
        Some(Done::Status { prop, done_names, .. }) => {
            props[prop]["status"]["name"].as_str().map(|n| done_names.iter().any(|d| d == n)).unwrap_or(false)
        }
        None => false,
    }
}

/// Only real Notion web links are passed to the widget (it opens them in the browser).
fn safe_link(u: &str) -> Option<String> {
    let p = url::Url::parse(u).ok()?;
    let host = p.host_str()?.to_ascii_lowercase();
    (p.scheme() == "https" && (host == "notion.so" || host.ends_with(".notion.so"))).then(|| u.to_string())
}

/// Turns one query result into a widget item.
pub fn item(page: &Value, setup: &Setup) -> Option<Value> {
    let id = page["id"].as_str().filter(|s| is_id(s))?;
    if page["in_trash"].as_bool() == Some(true) || page["archived"].as_bool() == Some(true) {
        return None;
    }
    let props = &page["properties"];
    let mut title: String = plain(&props[&setup.title_prop]["title"]).chars().take(200).collect();
    if title.trim().is_empty() {
        title = "Untitled".into();
    }
    let due = setup.date_prop.as_ref().and_then(|d| props[d]["date"]["start"].as_str()).map(|s| s.chars().take(30).collect::<String>());
    Some(json!({
        "id": id,
        "title": title,
        "due": due,
        "done": is_done(page, &setup.done),
        "url": page["url"].as_str().and_then(safe_link),
    }))
}

impl Notion {
    /// The open items of the database, soonest due first.
    pub async fn items(&self, store: &Store, client: &reqwest::Client) -> Result<Value, String> {
        let Some(setup) = load(store) else {
            return Ok(json!({ "needsSetup": true }));
        };
        let body = json!({ "page_size": 100, "sorts": [{ "timestamp": "created_time", "direction": "descending" }] });
        let j = call(client, &setup.token, reqwest::Method::POST, &format!("/data_sources/{}/query", setup.data_source_id), Some(body)).await?;
        let mut items: Vec<Value> = j["results"]
            .as_array()
            .map(|a| a.iter().filter_map(|p| item(p, &setup)).filter(|i| i["done"] != true).collect())
            .unwrap_or_default();
        // Items with a date first (soonest first), then the rest newest first.
        items.sort_by(|a, b| match (a["due"].as_str(), b["due"].as_str()) {
            (Some(x), Some(y)) => x.cmp(y),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        });
        items.truncate(MAX_ITEMS);
        *self.shown.lock().unwrap_or_else(|e| e.into_inner()) =
            items.iter().filter_map(|i| i["id"].as_str().map(String::from)).collect();
        Ok(json!({
            "title": setup.title,
            "items": items,
            "canComplete": setup.done.is_some(),
            "link": format!("https://www.notion.so/{}", setup.database_id.replace('-', "")),
            "checkedAt": chrono::Utc::now().timestamp_millis(),
        }))
    }

    /// Ticks an item off (or back on) in Notion.
    pub async fn set_done(&self, store: &Store, client: &reqwest::Client, page_id: &str, done: bool) -> Result<(), String> {
        if !is_id(page_id) || !self.shown.lock().unwrap_or_else(|e| e.into_inner()).contains(page_id) {
            return Err("Not allowed".into());
        }
        let setup = load(store).ok_or("Notion isn't set up")?;
        let value = match &setup.done {
            Some(Done::Checkbox { prop }) => json!({ prop: { "checkbox": done } }),
            Some(Done::Status { prop, done_option, .. }) if done => json!({ prop: { "status": { "name": done_option } } }),
            // Un-ticking a status item puts it back to the first "To-do" option.
            Some(Done::Status { prop, todo_option: Some(t), .. }) => json!({ prop: { "status": { "name": t } } }),
            Some(Done::Status { .. }) => return Err("Can't un-tick this one here; change it in Notion".into()),
            None => return Err("This database has no Done column".into()),
        };
        call(client, &setup.token, reqwest::Method::PATCH, &format!("/pages/{page_id}"), Some(json!({ "properties": value }))).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_database_ids() {
        let want = "1a2b3c4d-5e6f-7a8b-9c0d-1e2f3a4b5c6d";
        for link in [
            "https://www.notion.so/myteam/Tasks-1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d?v=0123456789abcdef0123456789abcdef",
            "https://www.notion.so/1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d",
            "https://notion.so/Tasks-1a2b3c4d-5e6f-7a8b-9c0d-1e2f3a4b5c6d",
            "1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d",
        ] {
            assert_eq!(database_id(link).unwrap(), want, "{link}");
        }
        for bad in ["https://evil.example/1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d", "http://www.notion.so/1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d", "hello", ""] {
            assert!(database_id(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn checks_keys() {
        assert!(clean_token(" ntn_abcdefghijklmnopqrstuvwxyz0123456789 ").is_ok());
        assert!(clean_token("secret_abcdefghijklmnopqrstuvwxyz0123").is_ok());
        assert!(clean_token("ntn_short").is_err());
        assert!(clean_token("ntn_abc def ghijklmnopqrstuvwxyz0123456789").is_err());
        assert!(clean_token("Bearer ntn_abcdefghijklmnopqrstuvwxyz").is_err());
    }

    fn schema() -> Value {
        json!({ "properties": {
            "Name": { "id": "title", "type": "title", "title": {} },
            "Status": { "id": "s", "type": "status", "status": {
                "options": [{ "id": "a", "name": "Not started" }, { "id": "b", "name": "In progress" }, { "id": "c", "name": "Done" }, { "id": "d", "name": "Won't do" }],
                "groups": [{ "name": "To-do", "option_ids": ["a"] }, { "name": "In progress", "option_ids": ["b"] }, { "name": "Complete", "option_ids": ["c", "d"] }]
            }},
            "Due date": { "id": "d", "type": "date", "date": {} },
            "Created": { "id": "x", "type": "created_time", "created_time": {} }
        }})
    }

    #[test]
    fn reads_status_databases() {
        let (title, done, date) = read_schema(&schema()).unwrap();
        assert_eq!(title, "Name");
        assert_eq!(date.as_deref(), Some("Due date"));
        assert_eq!(
            done,
            Some(Done::Status {
                prop: "Status".into(),
                done_option: "Done".into(),
                done_names: vec!["Done".into(), "Won't do".into()],
                todo_option: Some("Not started".into())
            })
        );
    }

    #[test]
    fn prefers_a_done_checkbox() {
        let mut s = schema();
        s["properties"]["Pinned"] = json!({ "type": "checkbox", "checkbox": {} });
        s["properties"]["Done"] = json!({ "type": "checkbox", "checkbox": {} });
        let (_, done, _) = read_schema(&s).unwrap();
        assert_eq!(done, Some(Done::Checkbox { prop: "Done".into() }));
        assert!(read_schema(&json!({ "properties": { "Done": { "type": "checkbox" } } })).is_err());
    }

    #[test]
    fn turns_pages_into_items() {
        let (title_prop, done, date_prop) = read_schema(&schema()).unwrap();
        let setup = Setup {
            token: "ntn_x".into(),
            database_id: "x".into(),
            data_source_id: "y".into(),
            title: "Tasks".into(),
            title_prop,
            done,
            date_prop,
        };
        let page = json!({
            "id": "1a2b3c4d-5e6f-7a8b-9c0d-1e2f3a4b5c6d",
            "url": "https://www.notion.so/Buy-milk-1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d",
            "properties": {
                "Name": { "type": "title", "title": [{ "plain_text": "Buy " }, { "plain_text": "<b>milk</b>" }] },
                "Status": { "type": "status", "status": { "name": "Won't do" } },
                "Due date": { "type": "date", "date": { "start": "2026-12-09" } }
            }
        });
        let i = item(&page, &setup).unwrap();
        assert_eq!(i["title"], "Buy <b>milk</b>"); // the page shows it as text, never HTML
        assert_eq!(i["done"], true);
        assert_eq!(i["due"], "2026-12-09");
        let mut evil = page.clone();
        evil["url"] = json!("javascript:alert(1)");
        assert!(item(&evil, &setup).unwrap()["url"].is_null());
        evil["id"] = json!("../../users/me");
        assert!(item(&evil, &setup).is_none());
    }

    #[tokio::test]
    async fn only_shown_pages_can_be_changed() {
        let n = Notion::default();
        let dir = std::env::temp_dir().join(format!("dw-notion-{}", std::process::id()));
        let (store, _) = Store::load(dir.join("settings.json"));
        let c = crate::http::client();
        let r = n.set_done(&store, &c, "1a2b3c4d-5e6f-7a8b-9c0d-1e2f3a4b5c6d", true).await;
        assert_eq!(r, Err("Not allowed".into()));
        let _ = std::fs::remove_dir_all(dir);
    }
}
