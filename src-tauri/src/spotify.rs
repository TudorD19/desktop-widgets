//! Talks to Spotify using the official Spotify Web API.
//! Sign-in uses "PKCE", which only needs your Client ID (no secret to keep safe).

use crate::store::Store;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64URL;
use base64::Engine;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::Mutex;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

pub const REDIRECT_PORT: u16 = 8888;
pub const REDIRECT_URI: &str = "http://127.0.0.1:8888/callback";
const SCOPES: &str = "user-read-playback-state user-read-currently-playing user-modify-playback-state";
const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Tokens {
    access_token: String,
    refresh_token: String,
    /// Milliseconds since 1970 when the access token stops working.
    expires_at: i64,
}

#[derive(Default)]
pub struct Spotify {
    /// Only one token refresh at a time.
    token_lock: tokio::sync::Mutex<()>,
    /// The sign-in that is waiting for the browser, so a new one can cancel it.
    pending: Mutex<Option<tauri::async_runtime::JoinHandle<()>>>,
    /// The last state sent to the widget.
    pub last: Mutex<Option<Value>>,
    /// Wakes the polling loop up early (after play/pause, sign-in, etc).
    pub poke: tokio::sync::Notify,
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn load_tokens(store: &Store) -> Option<Tokens> {
    crate::secret::decrypt(store.get().spotify_tokens.as_deref())
}

/// Saves the sign-in encrypted (None signs out). If encryption fails, the saved
/// sign-in is left as it was and the tokens are never written in plain text.
fn save_tokens(store: &Store, t: Option<&Tokens>) -> Result<(), String> {
    let enc = match t {
        Some(t) => Some(crate::secret::encrypt(t).ok_or("Could not save the Spotify sign-in")?),
        None => None,
    };
    store.update(|s| s.spotify_tokens = enc);
    Ok(())
}

pub fn is_connected(store: &Store) -> bool {
    load_tokens(store).is_some_and(|t| !t.refresh_token.is_empty())
}

pub fn disconnect(store: &Store) {
    // Signing out stores nothing, so it can't fail.
    let _ = save_tokens(store, None);
}

fn random_b64(len: usize) -> String {
    let mut buf = vec![0u8; len];
    rand::thread_rng().fill_bytes(&mut buf);
    B64URL.encode(buf)
}

fn page(message: &str) -> String {
    let body = format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Desktop Widgets</title></head>\
         <body style=\"font-family:Segoe UI,sans-serif;background:#121212;color:#fff;display:grid;place-items:center;height:100vh;margin:0\">\
         <div style=\"text-align:center\"><h2>{message}</h2><p>You can close this tab.</p></div></body></html>"
    );
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Reads one HTTP request and returns its path + query, e.g. "/callback?code=...".
async fn read_request_target(stream: &mut tokio::net::TcpStream) -> Option<String> {
    // The whole request must arrive within 10 seconds, so a program that connects and
    // then sends nothing (or one byte at a time) can't block the sign-in.
    tokio::time::timeout(Duration::from_secs(10), read_request_line(stream)).await.ok().flatten()
}

async fn read_request_line(stream: &mut tokio::net::TcpStream) -> Option<String> {
    let mut buf = Vec::with_capacity(2048);
    let mut chunk = [0u8; 1024];
    loop {
        let n = stream.read(&mut chunk).await.ok()?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        if buf.windows(4).any(|w| w == b"\r\n\r\n") || buf.len() > 16 * 1024 {
            break;
        }
    }
    let text = String::from_utf8_lossy(&buf);
    let first = text.lines().next()?;
    let mut parts = first.split_whitespace();
    if parts.next()? != "GET" {
        return None;
    }
    let target = parts.next()?;
    // Only "/path?query" forms; nothing that could change which host the URL points to.
    target.starts_with('/').then(|| target.to_string())
}

/// Only plain https image links, with no characters that could break out of the
/// widget's CSS `url("...")`.
fn safe_image_url(u: &str) -> Option<String> {
    let ok = u.starts_with("https://")
        && u.len() < 2048
        && !u.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '\'' | '(' | ')' | '\\' | '<' | '>'));
    ok.then(|| u.to_string())
}

impl Spotify {
    /// Opens the browser for the Spotify sign-in page and waits for the answer.
    pub async fn connect(&self, app: &tauri::AppHandle, store: &Store, client: &reqwest::Client) -> Result<(), String> {
        let client_id = store.get().spotify_client_id.trim().to_string();
        if client_id.is_empty() {
            return Err("Paste your Spotify Client ID first.".into());
        }

        // Cancel a sign-in that is still waiting, so its port is freed.
        if let Some(old) = self.pending.lock().unwrap_or_else(|e| e.into_inner()).take() {
            old.abort();
        }
        let mut listener = None;
        for _ in 0..10 {
            match TcpListener::bind(("127.0.0.1", REDIRECT_PORT)).await {
                Ok(l) => {
                    listener = Some(l);
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
                Err(e) => return Err(e.to_string()),
            }
        }
        let listener = listener.ok_or_else(|| {
            format!("Port {REDIRECT_PORT} is busy. Close other apps using it and try again.")
        })?;

        let verifier = random_b64(48);
        let challenge = B64URL.encode(Sha256::digest(verifier.as_bytes()));
        let state = random_b64(12);

        let mut auth = url::Url::parse("https://accounts.spotify.com/authorize").unwrap();
        auth.query_pairs_mut()
            .append_pair("client_id", &client_id)
            .append_pair("response_type", "code")
            .append_pair("redirect_uri", REDIRECT_URI)
            .append_pair("code_challenge_method", "S256")
            .append_pair("code_challenge", &challenge)
            .append_pair("scope", SCOPES)
            .append_pair("state", &state);

        type Answer = Result<(String, tokio::net::TcpStream), String>;
        let (tx, rx) = tokio::sync::oneshot::channel::<Answer>();
        let task = tauri::async_runtime::spawn(async move {
            let wait = async {
                loop {
                    let mut stream = match listener.accept().await {
                        Ok((s, _)) => s,
                        Err(_) => {
                            tokio::time::sleep(Duration::from_millis(200)).await;
                            continue;
                        }
                    };
                    let Some(target) = read_request_target(&mut stream).await else { continue };
                    let Ok(url) = url::Url::parse(&format!("http://127.0.0.1{target}")) else { continue };
                    if url.path() != "/callback" {
                        // e.g. the browser asking for /favicon.ico
                        let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
                        continue;
                    }
                    let q: std::collections::HashMap<String, String> = url.query_pairs().into_owned().collect();
                    let result = if let Some(err) = q.get("error") {
                        Err(if err == "access_denied" { "Spotify sign-in was cancelled.".to_string() } else { err.clone() })
                    } else if q.get("state") != Some(&state) {
                        Err("Sign-in did not match. Try again.".to_string())
                    } else if let Some(code) = q.get("code") {
                        Ok(code.clone())
                    } else {
                        Err("Spotify didn't send a sign-in code. Try again.".to_string())
                    };
                    return match result {
                        Ok(code) => Ok((code, stream)),
                        Err(e) => {
                            let msg = format!("Spotify sign-in didn't work: {}", escape_html(&e));
                            let _ = stream.write_all(page(&msg).as_bytes()).await;
                            Err(e)
                        }
                    };
                }
            };
            let result = match tokio::time::timeout(SIGN_IN_TIMEOUT, wait).await {
                Ok(r) => r,
                Err(_) => Err("Sign-in timed out.".to_string()),
            };
            let _ = tx.send(result);
        });
        *self.pending.lock().unwrap_or_else(|e| e.into_inner()) = Some(task);

        use tauri_plugin_opener::OpenerExt;
        if let Err(e) = app.opener().open_url(auth.as_str(), None::<&str>) {
            return Err(format!("Could not open your web browser: {e}"));
        }

        let (code, mut stream) = rx.await.map_err(|_| "Sign-in was restarted.".to_string())??;
        let result = self.exchange_code(store, client, &client_id, &code, &verifier).await;
        let msg = match &result {
            Ok(()) => "✅ Spotify is connected!".to_string(),
            Err(e) => format!("Something went wrong: {}", escape_html(e)),
        };
        let _ = stream.write_all(page(&msg).as_bytes()).await;
        let _ = stream.flush().await;
        result
    }

    async fn exchange_code(&self, store: &Store, client: &reqwest::Client, client_id: &str, code: &str, verifier: &str) -> Result<(), String> {
        let r = client
            .post("https://accounts.spotify.com/api/token")
            .form(&[
                ("grant_type", "authorization_code"),
                ("code", code),
                ("redirect_uri", REDIRECT_URI),
                ("client_id", client_id),
                ("code_verifier", verifier),
            ])
            .send()
            .await
            .map_err(|e| crate::http::friendly(&e))?;
        let ok = r.status().is_success();
        let j: Value = r.json().await.unwrap_or(Value::Null);
        if !ok {
            return Err(j["error_description"].as_str().or(j["error"].as_str()).unwrap_or("Token request failed").to_string());
        }
        let tokens = Tokens {
            access_token: j["access_token"].as_str().unwrap_or_default().to_string(),
            refresh_token: j["refresh_token"].as_str().unwrap_or_default().to_string(),
            expires_at: now_ms() + (j["expires_in"].as_i64().unwrap_or(3600) - 60) * 1000,
        };
        if tokens.refresh_token.is_empty() || tokens.access_token.is_empty() {
            return Err("Spotify didn't send a sign-in token. Try again.".into());
        }
        save_tokens(store, Some(&tokens))
    }

    /// A working access token, refreshed if it ran out. None = not signed in.
    async fn access_token(&self, store: &Store, client: &reqwest::Client) -> Result<Option<String>, String> {
        let _guard = self.token_lock.lock().await;
        let Some(t) = load_tokens(store) else { return Ok(None) };
        if !t.access_token.is_empty() && now_ms() < t.expires_at {
            return Ok(Some(t.access_token));
        }
        let client_id = store.get().spotify_client_id.trim().to_string();
        let r = client
            .post("https://accounts.spotify.com/api/token")
            .form(&[
                ("grant_type", "refresh_token"),
                ("refresh_token", t.refresh_token.as_str()),
                ("client_id", client_id.as_str()),
            ])
            .send()
            .await
            .map_err(|e| crate::http::friendly(&e))?;
        let ok = r.status().is_success();
        let j: Value = r.json().await.unwrap_or(Value::Null);
        if !ok {
            if j["error"] == "invalid_grant" || j["error"] == "invalid_client" {
                // The sign-in was revoked (or the Client ID changed): ask again.
                let _ = save_tokens(store, None);
                return Ok(None);
            }
            return Err(j["error_description"].as_str().unwrap_or("Could not refresh Spotify sign-in").to_string());
        }
        let new = Tokens {
            access_token: j["access_token"].as_str().unwrap_or_default().to_string(),
            refresh_token: j["refresh_token"].as_str().map(str::to_string).unwrap_or(t.refresh_token),
            expires_at: now_ms() + (j["expires_in"].as_i64().unwrap_or(3600) - 60) * 1000,
        };
        save_tokens(store, Some(&new))?;
        Ok(Some(new.access_token))
    }

    async fn api(&self, store: &Store, client: &reqwest::Client, method: reqwest::Method, path: &str) -> Result<(u16, Value), String> {
        let Some(token) = self.access_token(store, client).await? else { return Ok((0, Value::Null)) };
        let mut req = client.request(method.clone(), format!("https://api.spotify.com/v1{path}")).bearer_auth(token);
        if method != reqwest::Method::GET {
            // Spotify wants a body length on PUT/POST.
            req = req.header("Content-Length", "0");
        }
        let r = req.send().await.map_err(|e| crate::http::friendly(&e))?;
        let status = r.status().as_u16();
        let body = if status == 204 { Value::Null } else { r.json().await.unwrap_or(Value::Null) };
        Ok((status, body))
    }

    pub async fn now_playing(&self, store: &Store, client: &reqwest::Client) -> Value {
        if !is_connected(store) {
            return json!({ "connected": false });
        }
        let (status, j) = match self.api(store, client, reqwest::Method::GET, "/me/player?additional_types=episode").await {
            Ok(r) => r,
            Err(e) => return json!({ "connected": true, "error": e }),
        };
        now_playing_from(status, &j)
    }

    pub async fn control(&self, store: &Store, client: &reqwest::Client, action: &str) -> Value {
        let (method, path) = match action {
            "play" => (reqwest::Method::PUT, "/me/player/play"),
            "pause" => (reqwest::Method::PUT, "/me/player/pause"),
            "next" => (reqwest::Method::POST, "/me/player/next"),
            "previous" => (reqwest::Method::POST, "/me/player/previous"),
            _ => return json!({ "error": "Unknown action" }),
        };
        match self.api(store, client, method, path).await {
            Ok((0, _)) => json!({ "error": "Connect Spotify in Settings first." }),
            Ok((403, _)) => json!({ "error": "Controls need Spotify Premium." }),
            Ok((404, _)) => json!({ "error": "Open Spotify on a device first." }),
            Ok((s, j)) if s >= 400 => {
                json!({ "error": j["error"]["message"].as_str().map(str::to_string).unwrap_or(format!("Spotify error {s}")) })
            }
            Ok(_) => json!({ "ok": true }),
            Err(e) => json!({ "error": e }),
        }
    }
}

/// Turns Spotify's answer into what the widget shows.
pub fn now_playing_from(status: u16, j: &Value) -> Value {
    match status {
        0 => return json!({ "connected": false }),
        403 => {
            return json!({ "connected": true, "error": "Spotify said no. The developer app owner needs Premium, and your account must be added under User Management." })
        }
        429 => return json!({ "connected": true, "error": "Spotify asked the app to slow down. It will try again soon." }),
        s if s >= 400 => {
            return json!({ "connected": true, "error": j["error"]["message"].as_str().map(str::to_string).unwrap_or(format!("Spotify error {s}")) })
        }
        _ => {}
    }
    let item = &j["item"];
    if status == 204 || !item.is_object() {
        return json!({ "connected": true, "idle": true });
    }
    let images = item["album"]["images"].as_array().or(item["images"].as_array()).or(item["show"]["images"].as_array());
    let artists: Vec<&str> = item["artists"].as_array().map(|a| a.iter().filter_map(|x| x["name"].as_str()).collect()).unwrap_or_default();
    let artist = if artists.is_empty() { item["show"]["name"].as_str().unwrap_or("").to_string() } else { artists.join(", ") };
    json!({
        "connected": true,
        "isPlaying": j["is_playing"].as_bool().unwrap_or(false),
        "title": item["name"].as_str().unwrap_or(""),
        "artist": artist,
        "album": item["album"]["name"].as_str().unwrap_or(""),
        "art": images.and_then(|i| i.first()).and_then(|i| i["url"].as_str()).and_then(safe_image_url),
        "progressMs": j["progress_ms"].as_i64().unwrap_or(0),
        "durationMs": item["duration_ms"].as_i64().unwrap_or(0),
        "device": j["device"]["name"].as_str().unwrap_or(""),
        "fetchedAt": now_ms(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playing_state() {
        let j = json!({
            "is_playing": true, "progress_ms": 1000,
            "device": { "name": "Laptop" },
            "item": { "name": "Song", "duration_ms": 200000, "artists": [{ "name": "A" }, { "name": "B" }],
                      "album": { "name": "Al", "images": [{ "url": "https://i.scdn.co/x" }] } }
        });
        let s = now_playing_from(200, &j);
        assert_eq!(s["title"], "Song");
        assert_eq!(s["artist"], "A, B");
        assert_eq!(s["art"], "https://i.scdn.co/x");
        assert_eq!(s["isPlaying"], true);
        assert_eq!(now_playing_from(204, &Value::Null)["idle"], true);
        assert!(now_playing_from(403, &Value::Null)["error"].is_string());
        assert_eq!(now_playing_from(0, &Value::Null)["connected"], false);
        assert!(safe_image_url("https://i.scdn.co/image/ab67").is_some());
        assert!(safe_image_url("https://x/\"); background:url(http://evil)").is_none());
        assert!(safe_image_url("http://i.scdn.co/x").is_none());
    }

    #[test]
    fn pkce_values() {
        let v = random_b64(48);
        assert_eq!(v.len(), 64);
        assert!(v.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
    }
}
