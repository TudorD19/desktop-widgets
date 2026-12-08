//! Small helpers for downloading things from the internet.

use std::time::Duration;

pub fn client() -> reqwest::Client {
    // HTTPS needs a crypto library chosen once for the whole app. (Doing it again is harmless.)
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder()
        .user_agent(concat!("DesktopWidgets/", env!("CARGO_PKG_VERSION"), " (+https://github.com/a-miras/desktop-widgets)"))
        // Never follow a redirect to this computer or the home network (see is_public_url).
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 {
                attempt.error("too many redirects")
            } else if !is_public_url(attempt.url()) {
                attempt.error("redirect to a private address")
            } else {
                attempt.follow()
            }
        }))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(25))
        .build()
        .expect("could not create the HTTP client")
}

/// True for normal internet addresses. False for this computer ("localhost"), the home
/// network (192.168.x.x, 10.x.x.x, router names ending in .local, ...) and non-web links.
/// Links that people paste (calendars, news feeds) must pass this, so a bad link can't
/// make the app poke at your router or other devices at home.
pub fn is_public_url(u: &url::Url) -> bool {
    if u.scheme() != "https" && u.scheme() != "http" {
        return false;
    }
    if !u.username().is_empty() || u.password().is_some() {
        return false;
    }
    match u.host() {
        Some(url::Host::Domain(d)) => {
            let d = d.trim_end_matches('.').to_ascii_lowercase();
            !(d == "localhost"
                || d.ends_with(".localhost")
                || d.ends_with(".local")
                || d.ends_with(".lan")
                || d.ends_with(".home")
                || d.ends_with(".internal")
                || d.ends_with(".home.arpa")
                || !d.contains('.'))
        }
        Some(url::Host::Ipv4(ip)) => is_public_v4(ip),
        Some(url::Host::Ipv6(ip)) => {
            if let Some(v4) = ip.to_ipv4_mapped() {
                return is_public_v4(v4);
            }
            let seg = ip.segments();
            !(ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_multicast()
                || (seg[0] & 0xfe00) == 0xfc00 // unique local
                || (seg[0] & 0xffc0) == 0xfe80) // link local
        }
        None => false,
    }
}

fn is_public_v4(ip: std::net::Ipv4Addr) -> bool {
    let o = ip.octets();
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_documentation()
        || o[0] == 0
        || (o[0] == 100 && (64..128).contains(&o[1]))) // carrier-grade NAT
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

    #[test]
    fn private_addresses_are_refused() {
        let ok = |s: &str| super::is_public_url(&url::Url::parse(s).unwrap());
        assert!(ok("https://calendar.google.com/calendar/ical/x/basic.ics"));
        assert!(ok("http://feeds.bbci.co.uk/news/rss.xml"));
        for bad in [
            "http://localhost:8888/callback",
            "http://127.0.0.1/",
            "http://192.168.1.1/admin",
            "http://10.0.0.5/",
            "http://172.16.0.1/",
            "http://169.254.169.254/latest/meta-data",
            "http://[::1]/",
            "http://[::ffff:127.0.0.1]/",
            "http://[fe80::1]/",
            "http://router.local/",
            "http://printer/",
            "http://0.0.0.0/",
            "http://100.64.0.1/",
            "https://user:pass@example.com/",
            "file:///C:/Windows/win.ini",
            "ftp://example.com/",
        ] {
            assert!(!ok(bad), "{bad}");
        }
    }
}
