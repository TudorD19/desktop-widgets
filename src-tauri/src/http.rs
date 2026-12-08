//! Small helpers for downloading things from the internet.

use std::net::{IpAddr, SocketAddr};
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
        // Check the address a name really points to, every time the app connects, so a
        // public-looking name can't lead to this computer or the home network (see PublicOnly).
        .dns_resolver(PublicOnly)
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
        Some(url::Host::Ipv4(ip)) => is_public_ip(IpAddr::V4(ip)),
        Some(url::Host::Ipv6(ip)) => is_public_ip(IpAddr::V6(ip)),
        None => false,
    }
}

/// True for an address on the public internet. False for this computer, the home network
/// and other special ranges.
pub fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_v4(v4),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_public_v4(v4);
            }
            let seg = v6.segments();
            !(v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (seg[0] & 0xfe00) == 0xfc00 // unique local
                || (seg[0] & 0xffc0) == 0xfe80 // link local
                || (seg[0] == 0x64 && seg[1] == 0xff9b) // NAT64: can lead to a private IPv4 address
                || (seg[0..6] == [0, 0, 0, 0, 0, 0])) // old "IPv4-compatible" form (::a.b.c.d)
        }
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
        || (o[0] == 100 && (64..128).contains(&o[1])) // carrier-grade NAT
        || (o[0] == 198 && (o[1] == 18 || o[1] == 19)) // network testing
        || o[0] >= 240) // reserved
}

/// The error when a name only points to this computer or the home network.
#[derive(Debug)]
pub struct PrivateAddress(String);

impl std::fmt::Display for PrivateAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} points to this computer or your home network, which isn't allowed", self.0)
    }
}

impl std::error::Error for PrivateAddress {}

/// Keeps only public internet addresses. Errors if none are left.
pub fn only_public(name: &str, addrs: impl Iterator<Item = SocketAddr>) -> Result<Vec<SocketAddr>, PrivateAddress> {
    let public: Vec<SocketAddr> = addrs.filter(|a| is_public_ip(a.ip())).collect();
    if public.is_empty() {
        Err(PrivateAddress(name.to_string()))
    } else {
        Ok(public)
    }
}

/// Looks names up like Windows normally does, then drops every address that isn't on the
/// public internet. `is_public_url` only checks the text of a link; this checks where the
/// name really leads when the app connects, so tricks like a public name that points to
/// 192.168.1.1 (or one that changes its answer between two lookups, "DNS rebinding") fail.
/// Addresses typed as numbers (like 192.168.1.1) are never looked up; is_public_url
/// refuses those. With a proxy, this checks the proxy's name and the proxy looks up the rest.
struct PublicOnly;

impl reqwest::dns::Resolve for PublicOnly {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let host = name.as_str().to_string();
        Box::pin(async move {
            // Port 0 is replaced with the link's own port by reqwest.
            let found = tokio::net::lookup_host((host.as_str(), 0)).await?;
            let addrs: reqwest::dns::Addrs = Box::new(only_public(&host, found)?.into_iter());
            Ok(addrs)
        })
    }
}

/// Turns low-level network errors into something a person can understand.
pub fn friendly(e: &reqwest::Error) -> String {
    let mut cause: Option<&(dyn std::error::Error + 'static)> = Some(e);
    while let Some(c) = cause {
        if let Some(p) = c.downcast_ref::<PrivateAddress>() {
            let mut msg = p.to_string();
            if let Some(first) = msg.get(..1) {
                msg = first.to_uppercase() + &msg[1..];
            }
            return format!("{msg}.");
        }
        cause = c.source();
    }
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
    use super::*;

    #[test]
    fn client_builds() {
        let _ = super::client();
    }

    #[test]
    fn private_ips_are_refused() {
        for bad in [
            "127.0.0.1", "10.1.2.3", "172.31.0.1", "192.168.0.10", "169.254.169.254", "0.0.0.0", "100.100.0.1",
            "198.18.0.1", "240.0.0.1", "255.255.255.255", "224.0.0.1", "::1", "::", "fe80::1", "fd00::1",
            "::ffff:192.168.1.1", "64:ff9b::c0a8:101", "::192.168.1.1",
        ] {
            assert!(!is_public_ip(bad.parse().unwrap()), "{bad}");
        }
        for good in ["1.1.1.1", "142.250.180.14", "2606:4700:4700::1111", "::ffff:8.8.8.8"] {
            assert!(is_public_ip(good.parse().unwrap()), "{good}");
        }
    }

    #[test]
    fn only_public_addresses_are_kept() {
        let a = |s: &str| -> SocketAddr { s.parse().unwrap() };
        // A name that leads only home is refused...
        assert!(only_public("evil.example", [a("192.168.1.1:0"), a("[::1]:0")].into_iter()).is_err());
        // ...and from a mixed answer only the public address is used.
        assert_eq!(only_public("x.example", [a("10.0.0.1:0"), a("93.184.215.14:0")].into_iter()).unwrap(), vec![a("93.184.215.14:0")]);
    }

    #[tokio::test]
    async fn names_leading_to_this_computer_are_refused() {
        // "localhost" is the one name that always leads to this computer, even offline.
        use reqwest::dns::Resolve;
        let r = PublicOnly.resolve("localhost".parse().unwrap()).await;
        let err = r.err().expect("localhost must be refused");
        assert!(err.downcast_ref::<PrivateAddress>().is_some(), "{err}");

        // The same through a real request: the app's client refuses it with a clear message.
        let e = client().get("http://localhost:9/").send().await.unwrap_err();
        assert!(friendly(&e).contains("home network"), "{}", friendly(&e));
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
