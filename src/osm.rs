//! The PHP app's `NominatimClient`: place search on OpenStreetMap's Nominatim, normalised to the
//! `osm_*` columns the portal stores, cached for 30 days and spaced out to Nominatim's one request
//! per second.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use laravel::cache;
use laravel::config::Section;
use laravel::http::client;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

/// `$minIntervalMs`: Nominatim's usage policy allows one request per second.
const MIN_INTERVAL: Duration = Duration::from_millis(1100);

static LAST_REQUEST: Mutex<Option<Instant>> = Mutex::new(None);

#[derive(Clone, Section)]
pub struct NominatimConfig {
    #[env("NOMINATIM_URL")]
    pub url: Option<String>,
    #[env("NOMINATIM_USER_AGENT")]
    pub user_agent: Option<String>,
}

/// One search hit, as `NominatimClient::normalise` shapes it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub osm_type: String,
    pub osm_id: i64,
    pub osm_name: Option<String>,
    pub osm_address: Option<String>,
    pub osm_lat: Option<f64>,
    pub osm_lon: Option<f64>,
    pub importance: Option<f64>,
    pub category: Option<String>,
    pub wikidata: Option<String>,
    pub wikipedia: Option<String>,
    pub population: Option<i64>,
}

/// Nominatim answered with an error or not at all.
#[derive(Debug, thiserror::Error)]
#[error("Nominatim is unavailable")]
struct Unavailable;

/// `trySearch()`'s answer: the places, and whether Nominatim failed, which an empty answer alone
/// cannot tell from zero hits.
pub struct Search {
    pub places: Vec<Place>,
    pub failed: bool,
}

/// `search()`: up to `limit` places for a query of at least three characters, optionally within
/// one country; an outage reads as no places.
pub async fn search(query: &str, country: Option<&str>, limit: u32) -> laravel::Result<Vec<Place>> {
    Ok(try_search(query, country, limit, None).await?.places)
}

/// The settlements a city dialog offers: Nominatim's `featureType=settlement`, then only
/// `place` and `boundary` hits, as most European towns are boundary relations (issue #148).
pub async fn settlements(query: &str, country: Option<&str>) -> laravel::Result<Search> {
    let mut search = try_search(query, country, 5, Some("settlement")).await?;
    search
        .places
        .retain(|place| matches!(place.category.as_deref(), Some("place" | "boundary")));

    Ok(search)
}

/// `trySearch()`: answers are cached for 30 days, the empty ones too; a failure is not, so a
/// later attempt asks again.
pub async fn try_search(
    query: &str,
    country: Option<&str>,
    limit: u32,
    feature_type: Option<&str>,
) -> laravel::Result<Search> {
    let query = crate::php::trim(query);
    if query.chars().count() < 3 {
        return Ok(Search {
            places: Vec::new(),
            failed: false,
        });
    }

    let mut params = Map::new();
    params.insert("q".into(), query.into());
    params.insert("format".into(), "jsonv2".into());
    params.insert("addressdetails".into(), 1.into());
    params.insert("extratags".into(), 1.into());
    params.insert("limit".into(), limit.into());
    if let Some(country) = country.filter(|country| !country.is_empty()) {
        params.insert("countrycodes".into(), country.to_lowercase().into());
    }
    if let Some(feature_type) = feature_type {
        params.insert("featureType".into(), feature_type.into());
    }
    let params = Value::Object(params);
    let key = format!("osm:search:{}", hex::encode(Sha256::digest(params.to_string())));

    let found = cache::remember(&key, 30.days(), async || {
        let rows = get("/search", &params).await?;
        Ok(rows.iter().filter_map(normalise).collect::<Vec<_>>())
    })
    .await;

    match found {
        Ok(places) => Ok(Search { places, failed: false }),
        Err(error) if error.is::<Unavailable>() => Ok(Search {
            places: Vec::new(),
            failed: true,
        }),
        Err(error) => Err(error),
    }
}

async fn get(path: &str, params: &Value) -> laravel::Result<Vec<Value>> {
    throttle().await;

    let config = laravel::config().section::<NominatimConfig>().clone();
    let base = config
        .url
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| "https://nominatim.openstreetmap.org".to_owned());
    let agent = config
        .user_agent
        .filter(|agent| !agent.is_empty())
        .unwrap_or_else(|| format!("einundzwanzig-portal/1.0 (+{})", laravel::config().app.url));

    let response = client::get(format!("{}{path}", base.trim_end_matches('/')))
        .query(params.clone())
        .header("User-Agent", agent)
        .timeout(10.seconds())
        .await
        .map_err(|_| Unavailable)?;
    if !response.successful() {
        return Err(Unavailable.into());
    }

    match response.json::<Value>() {
        Ok(Value::Array(rows)) => Ok(rows),
        _ => Err(Unavailable.into()),
    }
}

/// Waits until the last request is at least [`MIN_INTERVAL`] ago, for every caller in this process.
async fn throttle() {
    let wait = {
        let mut last = LAST_REQUEST.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let now = Instant::now();
        let wait = last.map_or(Duration::ZERO, |at| MIN_INTERVAL.saturating_sub(now.duration_since(at)));
        *last = Some(now + wait);
        wait
    };
    if !wait.is_zero() {
        laravel::task::sleep(wait).await;
    }
}

/// `normalise()`: a row without `osm_type` and `osm_id` is dropped; a plain address without a
/// `name` takes the first part of its `display_name`.
fn normalise(row: &Value) -> Option<Place> {
    let osm_type = scalar(row.get("osm_type")?)?;
    let osm_id = integer(row.get("osm_id")?)?;
    let display = row.get("display_name").and_then(scalar).unwrap_or_default();
    let mut name = row.get("name").and_then(scalar).unwrap_or_default();
    if name.is_empty() {
        name = crate::php::trim(display.split(',').next().unwrap_or_default()).to_owned();
    }
    let extra = match row.get("extratags") {
        Some(Value::Object(extra)) => extra.clone(),
        _ => Map::new(),
    };

    Some(Place {
        osm_type,
        osm_id,
        osm_name: (!name.is_empty()).then(|| truncate(&name, 255)),
        osm_address: (!display.is_empty()).then(|| truncate(&display, 255)),
        osm_lat: row.get("lat").and_then(float),
        osm_lon: row.get("lon").and_then(float),
        importance: row.get("importance").and_then(float),
        category: row
            .get("category")
            .or_else(|| row.get("class"))
            .filter(|value| !value.is_null())
            .and_then(scalar),
        wikidata: tag(&extra, "wikidata", 32),
        wikipedia: tag(&extra, "wikipedia", 255),
        population: extra
            .get("population")
            .and_then(|value| crate::php::validate::number(Some(value)).map(|number| number as i64)),
    })
}

fn tag(extra: &Map<String, Value>, key: &str, max: usize) -> Option<String> {
    let value = extra.get(key).and_then(scalar).unwrap_or_default();
    let value = crate::php::trim(&value);
    (!value.is_empty()).then(|| truncate(value, max))
}

/// `(string)` of a JSON scalar.
fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(if *flag { "1" } else { "" }.to_owned()),
        Value::Null => Some(String::new()),
        _ => None,
    }
}

/// `(int)` of a JSON scalar; `None` when there is nothing to read.
fn integer(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64().or_else(|| number.as_f64().map(|number| number as i64)),
        Value::String(text) => Some(crate::php::trim(text).parse().unwrap_or(0)),
        _ => None,
    }
}

/// `(float)` of a coordinate or score; Nominatim sends them as decimal strings.
fn float(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => Some(crate::php::trim(text).parse().unwrap_or(0.0)),
        _ => None,
    }
}

fn truncate(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}
