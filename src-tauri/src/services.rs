//! Weather (Open-Meteo) and Claude status (public status page).
//! Both are free and need no account or key.

use crate::store::Settings;
use serde_json::{json, Value};

pub async fn search_city(client: &reqwest::Client, q: &str) -> Result<Value, String> {
    let q = q.trim();
    if q.is_empty() {
        return Ok(json!([]));
    }
    let mut url = url::Url::parse("https://geocoding-api.open-meteo.com/v1/search").unwrap();
    url.query_pairs_mut()
        .append_pair("count", "6")
        .append_pair("language", "en")
        .append_pair("format", "json")
        .append_pair("name", q);
    let j = crate::http::get_json(client, url.as_str(), "City search").await?;
    let results = j["results"].as_array().cloned().unwrap_or_default();
    Ok(Value::Array(
        results
            .into_iter()
            .filter(|r| r["latitude"].is_number() && r["longitude"].is_number())
            .map(|r| {
                let region: Vec<&str> = [r["admin1"].as_str(), r["country"].as_str()]
                    .into_iter()
                    .flatten()
                    .filter(|s| !s.is_empty())
                    .collect();
                json!({
                    "name": r["name"].as_str().unwrap_or("?"),
                    "region": region.join(", "),
                    "latitude": r["latitude"],
                    "longitude": r["longitude"],
                    "timezone": r["timezone"],
                })
            })
            .collect(),
    ))
}

pub async fn weather(client: &reqwest::Client, s: &Settings) -> Result<Value, String> {
    let Some(city) = &s.city else {
        return Ok(json!({ "needsCity": true }));
    };
    let celsius = s.units == "celsius";
    let mut url = url::Url::parse("https://api.open-meteo.com/v1/forecast").unwrap();
    url.query_pairs_mut()
        .append_pair("latitude", &city.latitude.to_string())
        .append_pair("longitude", &city.longitude.to_string())
        .append_pair(
            "current",
            "temperature_2m,apparent_temperature,weather_code,is_day,relative_humidity_2m,wind_speed_10m",
        )
        .append_pair("daily", "weather_code,temperature_2m_max,temperature_2m_min")
        .append_pair("temperature_unit", if celsius { "celsius" } else { "fahrenheit" })
        .append_pair("wind_speed_unit", if celsius { "kmh" } else { "mph" })
        .append_pair("timezone", "auto")
        .append_pair("forecast_days", "6");
    let j = crate::http::get_json(client, url.as_str(), "Weather service").await?;
    if !j["current"].is_object() || !j["daily"]["time"].is_array() {
        return Err("Weather service sent an answer the app couldn't read".into());
    }
    Ok(json!({ "city": city.name, "units": s.units, "current": j["current"], "daily": j["daily"] }))
}

const STATUS_PAGES: [&str; 2] = ["https://status.claude.com", "https://status.anthropic.com"];

pub async fn claude_status(client: &reqwest::Client) -> Result<Value, String> {
    let mut last_err = String::from("Could not reach the status page");
    for base in STATUS_PAGES {
        match crate::http::get_json(client, &format!("{base}/api/v2/summary.json"), "Status page").await {
            Ok(j) => return Ok(summarize_status(base, &j)),
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

pub fn summarize_status(base: &str, j: &Value) -> Value {
    let empty = Vec::new();
    let components: Vec<Value> = j["components"]
        .as_array()
        .unwrap_or(&empty)
        .iter()
        .filter(|c| !c["group"].as_bool().unwrap_or(false) && c["showcase"].as_bool() != Some(false))
        .map(|c| json!({ "name": c["name"].as_str().unwrap_or(""), "status": c["status"].as_str().unwrap_or("") }))
        .collect();
    let incidents: Vec<Value> = j["incidents"]
        .as_array()
        .unwrap_or(&empty)
        .iter()
        .filter(|i| !matches!(i["status"].as_str(), Some("resolved") | Some("postmortem")))
        .map(|i| {
            json!({
                "name": i["name"].as_str().unwrap_or("Incident"),
                "impact": i["impact"],
                "status": i["status"],
                // Only pass on real web links (the widget opens this in the browser).
                "url": i["shortlink"].as_str().filter(|u| u.starts_with("https://")),
            })
        })
        .collect();
    json!({
        "url": base,
        "indicator": j["status"]["indicator"].as_str().unwrap_or("none"),
        "description": j["status"]["description"].as_str().unwrap_or("Unknown"),
        "components": components,
        "incidents": incidents,
        "checkedAt": chrono::Utc::now().timestamp_millis(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_summary() {
        let j = json!({
            "status": { "indicator": "minor", "description": "Partially Degraded Service" },
            "components": [
                { "name": "claude.ai", "status": "operational", "group": false, "showcase": true },
                { "name": "Group", "status": "operational", "group": true },
                { "name": "Hidden", "status": "operational", "showcase": false }
            ],
            "incidents": [
                { "name": "Errors", "status": "investigating", "impact": "minor", "shortlink": "https://stspg.io/x" },
                { "name": "Old", "status": "resolved" }
            ]
        });
        let s = summarize_status("https://status.claude.com", &j);
        assert_eq!(s["indicator"], "minor");
        assert_eq!(s["components"].as_array().unwrap().len(), 1);
        assert_eq!(s["incidents"].as_array().unwrap().len(), 1);
        assert_eq!(s["incidents"][0]["url"], "https://stspg.io/x");
    }

    #[tokio::test]
    #[ignore]
    async fn online_services_work() {
        let c = crate::http::client();
        let cities = search_city(&c, "Chicago").await.unwrap();
        assert!(cities[0]["timezone"].is_string());
        let mut s = Settings::default();
        s.city = serde_json::from_value(cities[0].clone()).ok();
        let w = weather(&c, &s).await.unwrap();
        assert_eq!(w["daily"]["time"].as_array().unwrap().len(), 6);
        claude_status(&c).await.unwrap();
    }
}
