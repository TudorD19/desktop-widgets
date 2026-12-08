//! News widget: reads headlines from news sites' public RSS/Atom feeds.
//! Free, no account and no API key needed.

use crate::store::NewsSource;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub url: &'static str,
}

/// Ready-made sources people can switch on in Settings. More can be added by link.
pub const PRESETS: &[Preset] = &[
    Preset { id: "bbc", name: "BBC News", url: "https://feeds.bbci.co.uk/news/rss.xml" },
    Preset { id: "bbc-world", name: "BBC World", url: "https://feeds.bbci.co.uk/news/world/rss.xml" },
    Preset { id: "npr", name: "NPR", url: "https://feeds.npr.org/1001/rss.xml" },
    Preset { id: "guardian", name: "The Guardian", url: "https://www.theguardian.com/world/rss" },
    Preset { id: "nyt", name: "New York Times", url: "https://rss.nytimes.com/services/xml/rss/nyt/HomePage.xml" },
    Preset { id: "aljazeera", name: "Al Jazeera", url: "https://www.aljazeera.com/xml/rss/all.xml" },
    Preset { id: "verge", name: "The Verge", url: "https://www.theverge.com/rss/index.xml" },
    Preset { id: "ars", name: "Ars Technica", url: "https://feeds.arstechnica.com/arstechnica/index" },
    Preset { id: "hn", name: "Hacker News", url: "https://news.ycombinator.com/rss" },
    Preset { id: "science", name: "ScienceDaily", url: "https://www.sciencedaily.com/rss/top/science.xml" },
];

pub const MAX_SOURCES: usize = 12;
const MAX_ITEMS: usize = 40;
const CACHE_FOR: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, Clone, Serialize)]
pub struct Item {
    pub title: String,
    pub url: String,
    pub source: String,
    /// Milliseconds since 1970, if the feed says when it was published.
    pub time: Option<i64>,
}

struct Cached {
    items: Vec<Item>,
    fetched: Instant,
}

#[derive(Default)]
pub struct News {
    cache: Mutex<HashMap<String, Cached>>,
}

/// Checks a link someone typed and turns it into a proper https/http URL.
pub fn normalize_url(raw: &str) -> Result<String, String> {
    let mut s = raw.trim().to_string();
    if let Some(rest) = s.strip_prefix("feed://") {
        s = format!("https://{rest}");
    }
    if !s.contains("://") {
        s = format!("https://{s}");
    }
    let u = url::Url::parse(&s).map_err(|_| "That doesn't look like a link. Copy the whole address.".to_string())?;
    if u.scheme() != "https" && u.scheme() != "http" {
        return Err("The link should start with https://".into());
    }
    if u.host_str().is_none() {
        return Err("That doesn't look like a link. Copy the whole address.".into());
    }
    if !crate::http::is_public_url(&u) {
        return Err("That link points to this computer or your home network, which isn't allowed.".into());
    }
    Ok(u.to_string())
}

/// Parses an RSS or Atom document. Returns the feed's own title and its items.
pub fn parse(bytes: &[u8], base_url: &str, source_name: &str) -> Result<(String, Vec<Item>), String> {
    let feed = feed_rs::parser::Builder::new()
        .base_uri(Some(base_url))
        .build()
        .parse(bytes)
        .map_err(|_| "That link isn't a news feed (RSS or Atom).".to_string())?;
    let title = feed
        .title
        .map(|t| clean_text(&t.content))
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| source_name.to_string());
    let name = if source_name.is_empty() { title.clone() } else { source_name.to_string() };
    let base = url::Url::parse(base_url).ok();
    let items = feed
        .entries
        .into_iter()
        .filter_map(|e| {
            let title = clean_text(&e.title?.content);
            if title.is_empty() {
                return None;
            }
            // Prefer the "alternate" (web page) link.
            let link = e
                .links
                .iter()
                .find(|l| l.rel.as_deref().map_or(true, |r| r == "alternate"))
                .or_else(|| e.links.first())?;
            let href = match &base {
                Some(b) => b.join(link.href.trim()).ok()?.to_string(),
                None => link.href.trim().to_string(),
            };
            if !(href.starts_with("https://") || href.starts_with("http://")) {
                return None;
            }
            let time = e.published.or(e.updated).map(|t| t.timestamp_millis());
            Some(Item { title, url: href, source: name.clone(), time })
        })
        .take(MAX_ITEMS)
        .collect();
    Ok((title, items))
}

/// Removes HTML tags and turns common HTML codes (like &amp;) back into characters.
pub fn clean_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    let out = decode_entities(&out);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let end = tail.find(';').filter(|&e| e <= 10);
        let decoded = end.and_then(|e| {
            let name = &tail[1..e];
            let ch = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                "hellip" => Some('…'),
                "mdash" => Some('—'),
                "ndash" => Some('–'),
                "lsquo" => Some('‘'),
                "rsquo" => Some('’'),
                "ldquo" => Some('“'),
                "rdquo" => Some('”'),
                _ if name.starts_with("#x") || name.starts_with("#X") => {
                    u32::from_str_radix(&name[2..], 16).ok().and_then(char::from_u32)
                }
                _ if name.starts_with('#') => name[1..].parse::<u32>().ok().and_then(char::from_u32),
                _ => None,
            }?;
            Some((ch, e))
        });
        match decoded {
            Some((ch, e)) => {
                out.push(ch);
                rest = &tail[e + 1..];
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

impl News {
    async fn fetch(&self, client: &reqwest::Client, src: &NewsSource) -> Result<(String, Vec<Item>), String> {
        let r = client
            .get(&src.url)
            .header("Accept", "application/rss+xml, application/atom+xml, application/xml, text/xml, */*")
            .send()
            .await
            .map_err(|e| crate::http::friendly(&e))?;
        if !r.status().is_success() {
            return Err(format!("the site answered with error {}", r.status().as_u16()));
        }
        let bytes = crate::http::read_limited(r, 6 * 1024 * 1024).await?;
        let parsed = parse(&bytes, &src.url, &src.name)?;
        self.cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(src.url.clone(), Cached { items: parsed.1.clone(), fetched: Instant::now() });
        Ok(parsed)
    }

    /// Checks a new link works and returns the feed's name.
    pub async fn probe(&self, client: &reqwest::Client, url: &str) -> Result<String, String> {
        let (title, items) = self.fetch(client, &NewsSource { url: url.into(), name: String::new() }).await?;
        if items.is_empty() {
            return Err("That feed has no headlines.".into());
        }
        Ok(title)
    }

    /// Latest headlines from all chosen sources, newest first.
    pub async fn headlines(&self, client: &reqwest::Client, sources: Vec<NewsSource>) -> serde_json::Value {
        if sources.is_empty() {
            return serde_json::json!({ "needsSetup": true });
        }
        let jobs = sources.iter().map(|src| async move {
            let fresh = {
                let cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
                cache.get(&src.url).filter(|c| c.fetched.elapsed() < CACHE_FOR).map(|c| c.items.clone())
            };
            if let Some(items) = fresh {
                return Ok(items);
            }
            match self.fetch(client, src).await {
                Ok((_, items)) => Ok(items),
                Err(e) => {
                    // Keep showing the last headlines if the internet drops.
                    let cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
                    cache.get(&src.url).map(|c| c.items.clone()).ok_or(format!("{}: {e}", src.name))
                }
            }
        });
        let results = futures_util::future::join_all(jobs).await;
        let mut errors = Vec::new();
        let mut lists = Vec::new();
        for r in results {
            match r {
                Ok(items) => lists.push(items),
                Err(e) => errors.push(e),
            }
        }
        serde_json::json!({
            "items": merge(lists),
            "errors": errors,
            "checkedAt": chrono::Utc::now().timestamp_millis(),
        })
    }
}

/// Mixes several feeds together: dated headlines newest first. Undated ones
/// (some feeds have no dates) are spread in, taking turns between sources.
pub fn merge(lists: Vec<Vec<Item>>) -> Vec<Item> {
    let mut dated: Vec<Item> = Vec::new();
    let mut undated: Vec<Vec<Item>> = Vec::new();
    for list in lists {
        let (d, u): (Vec<Item>, Vec<Item>) = list.into_iter().partition(|i| i.time.is_some());
        dated.extend(d);
        undated.push(u);
    }
    dated.sort_by(|a, b| b.time.cmp(&a.time));
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut take = |i: Item, out: &mut Vec<Item>| {
        if seen.insert(i.url.clone()) {
            out.push(i);
        }
    };
    let mut dated = dated.into_iter();
    let mut undated: Vec<std::vec::IntoIter<Item>> = undated.into_iter().map(|v| v.into_iter()).collect();
    loop {
        let mut any = false;
        if let Some(i) = dated.next() {
            take(i, &mut out);
            any = true;
        }
        for u in undated.iter_mut() {
            if let Some(i) = u.next() {
                take(i, &mut out);
                any = true;
            }
        }
        if !any || out.len() >= MAX_ITEMS {
            break;
        }
    }
    out.truncate(MAX_ITEMS);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const RSS: &str = r#"<?xml version="1.0"?>
<rss version="2.0"><channel><title>Test &amp; News</title>
<item><title>First &amp; best</title><link>https://example.com/1</link><pubDate>Mon, 07 Dec 2026 10:00:00 GMT</pubDate></item>
<item><title><![CDATA[<b>Second</b> story]]></title><link>/2</link><pubDate>Mon, 07 Dec 2026 12:00:00 GMT</pubDate></item>
<item><title></title><link>https://example.com/3</link></item>
<item><title>Bad link</title><link>javascript:alert(1)</link></item>
</channel></rss>"#;

    const ATOM: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<feed xmlns="http://www.w3.org/2005/Atom"><title>Atom Feed</title>
<entry><title>Atom one</title><link rel="alternate" href="https://a.example/1"/><updated>2026-12-07T11:00:00Z</updated><id>1</id></entry>
</feed>"#;

    #[test]
    fn parses_rss() {
        let (title, items) = parse(RSS.as_bytes(), "https://example.com/feed.xml", "").unwrap();
        assert_eq!(title, "Test & News");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "First & best");
        assert_eq!(items[1].title, "Second story");
        assert_eq!(items[1].url, "https://example.com/2");
        assert_eq!(items[0].source, "Test & News");
    }

    #[test]
    fn parses_atom_and_merges_newest_first() {
        let (_, rss) = parse(RSS.as_bytes(), "https://example.com/feed.xml", "RSS").unwrap();
        let (_, atom) = parse(ATOM.as_bytes(), "https://a.example/feed", "Atom").unwrap();
        let all = merge(vec![rss, atom]);
        let titles: Vec<_> = all.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(titles, ["Second story", "Atom one", "First & best"]);
    }

    #[test]
    fn rejects_non_feeds() {
        assert!(parse(b"<html><body>hi</body></html>", "https://x.example", "").is_err());
    }

    #[test]
    fn cleans_text() {
        assert_eq!(clean_text("  A &lt;b&gt; &#39;q&#x27;  \n z "), "A <b> 'q' z");
        assert_eq!(clean_text("Tom &amp Jerry"), "Tom &amp Jerry");
    }

    #[test]
    fn normalizes_urls() {
        assert_eq!(normalize_url("example.com/rss").unwrap(), "https://example.com/rss");
        assert_eq!(normalize_url("feed://example.com/rss").unwrap(), "https://example.com/rss");
        assert!(normalize_url("ftp://example.com").is_err());
        assert!(normalize_url("javascript:alert(1)").is_err());
        assert!(normalize_url("http://192.168.0.1/rss").is_err());
        assert!(normalize_url("localhost:8888/callback").is_err());
    }

    #[test]
    fn presets_are_valid_and_unique() {
        let mut ids = std::collections::HashSet::new();
        for p in PRESETS {
            assert!(ids.insert(p.id));
            assert_eq!(normalize_url(p.url).unwrap(), p.url);
        }
    }

    /// Checks the ready-made feeds really work. Needs internet, so it only runs in CI
    /// (`cargo test -- --include-ignored`).
    #[tokio::test]
    #[ignore]
    async fn presets_work_online() {
        let client = crate::http::client();
        let news = News::default();
        let mut failed = Vec::new();
        for p in PRESETS {
            if let Err(e) = news.probe(&client, p.url).await {
                failed.push(format!("{}: {e}", p.name));
            }
        }
        assert!(failed.is_empty(), "feeds failed: {failed:?}");
    }
}
