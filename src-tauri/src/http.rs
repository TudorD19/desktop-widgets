//! Small helpers for downloading things from the internet.

use std::time::Duration;

pub fn client() -> reqwest::Client {
    // HTTPS needs a crypto library chosen once for the whole app. (Doing it again is harmless.)
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder()
        .user_agent(concat!("DesktopWidgets/", env!("CARGO_PKG_VERSION"), " (+https://github.com/a-miras/desktop-widgets)"))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(25))
        .build()
        .expect("could not create the HTTP client")
}

/// Turns low-level network errors into something a person can understand.
pub fn friendly(e: &reqwest::Error) -> String {
    if e.is_timeout() {
        "The connection timed out. Check your internet.".into()
    } else if e.is_connect() || e.is_request() {
        "No internet connection".into()
    } else {
        e.to_string()
    }
}

/// Downloads a response body, refusing anything bigger than `max_bytes`
/// (so a wrong link can't make the app use lots of memory).
pub async fn read_limited(mut resp: reqwest::Response, max_bytes: usize) -> Result<Vec<u8>, String> {
    if let Some(len) = resp.content_length() {
        if len as usize > max_bytes {
            return Err("That file is too big.".into());
        }
    }
    let mut out = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(|e| friendly(&e))? {
        if out.len() + chunk.len() > max_bytes {
            return Err("That file is too big.".into());
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

/// GET a URL and parse the JSON answer.
pub async fn get_json(client: &reqwest::Client, url: &str, what: &str) -> Result<serde_json::Value, String> {
    let r = client.get(url).send().await.map_err(|e| friendly(&e))?;
    if !r.status().is_success() {
        return Err(format!("{what} error {}", r.status().as_u16()));
    }
    let bytes = read_limited(r, 8 * 1024 * 1024).await?;
    serde_json::from_slice(&bytes).map_err(|_| format!("{what} sent an answer the app couldn't read"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn client_builds() {
        let _ = super::client();
    }
}
