//! Unsigned NIP-52 calendar payloads, built exactly as the PHP `NostrCalendarEventFactory` builds them.

use serde_json::Value;

use super::{Payload, geohash, timezone, topics};
use crate::php::{self, truthy};

pub const KIND_CALENDAR: u32 = 31924;

pub const KIND_TIME_BASED_EVENT: u32 = 31923;

const CANCELLED_TITLE_PREFIX: &str = "CANCELLED: ";

const CANCELLED_CONTENT_NOTICE: &str = "CANCELLED: this event is not taking place.";

const CANCELLED_STATUS: &str = "canceled";

const CANCELLED_LABEL_NAMESPACE: &str = "status";

const GEOHASH_PRECISION: usize = 5;

#[derive(Debug, Clone)]
pub struct City {
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
    pub region: Option<Region>,
    pub country: Country,
}

#[derive(Debug, Clone)]
pub struct Region {
    pub name: String,
    pub code: String,
}

#[derive(Debug, Clone)]
pub struct Country {
    pub name: String,
    pub code: String,
}

#[derive(Debug, Clone)]
pub struct Meetup {
    pub id: i64,
    pub name: String,
    pub intro: Option<String>,
    pub webpage: Option<String>,
    pub telegram_link: Option<String>,
    pub twitter_username: Option<String>,
    pub nostr: Option<String>,
    pub city: City,
}

#[derive(Debug, Clone)]
pub struct MeetupEvent {
    pub id: i64,
    pub title: Option<String>,
    pub description: Option<String>,
    pub start: i64,
    pub end: Option<i64>,
    pub is_cancelled: bool,
    pub location: Option<String>,
    pub osm_name: Option<String>,
    pub osm_position: Option<(f64, f64)>,
    pub links: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
#[error("a link entry holds a JSON {0}, which PHP would not cast to the same string")]
pub struct UnsupportedLink(pub &'static str);

/// The kind 31924 calendar of a meetup.
///
/// `event_coordinates` are the stored `nostr_coordinate`s of the meetup's events, ordered by
/// `start` then `id`; anything that is not a kind 31923 coordinate contributes no `a` tag.
pub fn meetup_payload(meetup: &Meetup, event_coordinates: &[String]) -> Payload {
    let mut payload = Payload {
        kind: KIND_CALENDAR,
        tags: Vec::new(),
        content: meetup.intro.clone().unwrap_or_default(),
    };
    payload.tag(&["d", &calendar_d_tag(meetup.id)]);
    payload.tag(&["title", &meetup.name]);

    if let Some(location) = meetup_location(&meetup.city) {
        payload.tag(&["location", &location]);
    }

    let city = &meetup.city;
    payload.tag(&["g", &geohash::encode(city.latitude, city.longitude, GEOHASH_PRECISION)]);

    for topic in topics::topic_tags(city) {
        payload.tag(&["t", &topic]);
    }

    for url in social_links(meetup) {
        payload.tag(&["r", &url]);
    }

    let event_prefix = format!("{KIND_TIME_BASED_EVENT}:");
    for coordinate in event_coordinates
        .iter()
        .filter(|coordinate| coordinate.starts_with(&event_prefix))
    {
        payload.tag(&["a", coordinate]);
    }

    without_line_separators(payload)
}

/// The kind 31923 event of a meetup event, pointing at the calendar published under `pubkey_hex`.
pub fn meetup_event_payload(event: &MeetupEvent, meetup: &Meetup, pubkey_hex: &str) -> Payload {
    let mut payload = Payload {
        kind: KIND_TIME_BASED_EVENT,
        tags: Vec::new(),
        content: event_content(event),
    };
    payload.tag(&["d", &event_d_tag(event.id)]);
    payload.tag(&["title", &event_title(event, meetup)]);

    if event.is_cancelled {
        payload.tag(&["status", CANCELLED_STATUS]);
        payload.tag(&["L", CANCELLED_LABEL_NAMESPACE]);
        payload.tag(&["l", CANCELLED_STATUS, CANCELLED_LABEL_NAMESPACE]);
    }

    payload.tag(&["start", &event.start.to_string()]);
    payload.tag(&["D", &(event.start / 86_400).to_string()]);

    if let Some(end) = event.end {
        payload.tag(&["end", &end.to_string()]);
    }

    let city = &meetup.city;
    let position = event.osm_position.unwrap_or((city.latitude, city.longitude));

    if let Some(zone) = timezone::for_location(Some(&city.country.code), Some(position)) {
        payload.tag(&["start_tzid", zone]);
    }

    let location = truthy(event.location.as_deref()).or_else(|| truthy(event.osm_name.as_deref()));
    if let Some(location) = location {
        payload.tag(&["location", location]);
    }

    payload.tag(&["g", &geohash::encode(position.0, position.1, GEOHASH_PRECISION)]);

    for topic in topics::topic_tags(city) {
        payload.tag(&["t", &topic]);
    }

    for url in &event.links {
        payload.tag(&["r", url]);
    }

    payload.tag(&[
        "a",
        &format!("{KIND_CALENDAR}:{pubkey_hex}:{}", calendar_d_tag(meetup.id)),
    ]);

    without_line_separators(payload)
}

/// The URLs of `MeetupEvent::linkList()`: the `links` column, or the legacy `link` when it is NULL.
pub fn link_urls(links: Option<&Value>, link: Option<&str>) -> Result<Vec<String>, UnsupportedLink> {
    let legacy = link.map(Value::from);
    let entries = match links {
        None | Some(Value::Null) => legacy.as_slice(),
        Some(Value::Array(entries)) => entries.as_slice(),
        Some(Value::Object(_)) => return Err(UnsupportedLink("object as the link list")),
        Some(_) => &[],
    };

    let mut urls = Vec::new();
    for entry in entries {
        let url = match entry {
            Value::Array(_) => String::new(),
            Value::Object(fields) => php_string(fields.get("url").unwrap_or(&Value::Null))?,
            scalar => php_string(scalar)?,
        };
        let url = php::trim(&url);
        if !url.is_empty() {
            urls.push(url.to_owned());
        }
    }

    Ok(urls)
}

/// The last stop before signing: no U+2028 or U+2029 in the content or any tag, whatever a legacy
/// row still holds, because swentel signed them with an id the relays refuse.
fn without_line_separators(payload: Payload) -> Payload {
    Payload {
        kind: payload.kind,
        tags: payload
            .tags
            .iter()
            .map(|tag| tag.iter().map(|value| php::without_line_separators(value)).collect())
            .collect(),
        content: php::without_line_separators(&payload.content),
    }
}

pub fn calendar_d_tag(meetup_id: i64) -> String {
    format!("meetup-{meetup_id}")
}

pub fn event_d_tag(event_id: i64) -> String {
    format!("meetup-event-{event_id}")
}

/// `kind:pubkey:d`, the address of a meetup's calendar under `pubkey_hex`.
pub fn calendar_coordinate(pubkey_hex: &str, meetup_id: i64) -> String {
    format!("{KIND_CALENDAR}:{pubkey_hex}:{}", calendar_d_tag(meetup_id))
}

/// `kind:pubkey:d`, the address of a meetup event under `pubkey_hex`.
pub fn event_coordinate(pubkey_hex: &str, event_id: i64) -> String {
    format!("{KIND_TIME_BASED_EVENT}:{pubkey_hex}:{}", event_d_tag(event_id))
}

fn meetup_location(city: &City) -> Option<String> {
    let parts: Vec<&str> = [city.name.as_str(), city.country.name.as_str()]
        .into_iter()
        .filter_map(|part| truthy(Some(part)))
        .collect();

    (!parts.is_empty()).then(|| parts.join(", "))
}

fn social_links(meetup: &Meetup) -> Vec<String> {
    let mut links = Vec::new();

    if let Some(webpage) = truthy(meetup.webpage.as_deref()) {
        links.push(webpage.to_owned());
    }
    if let Some(telegram) = truthy(meetup.telegram_link.as_deref()) {
        links.push(telegram.to_owned());
    }
    if let Some(twitter) = truthy(meetup.twitter_username.as_deref()) {
        links.push(format!("https://twitter.com/{twitter}"));
    }
    if let Some(npub) = meetup.nostr.as_deref().filter(|value| value.starts_with("npub1")) {
        links.push(format!("nostr:{npub}"));
    }

    links
}

fn event_title(event: &MeetupEvent, meetup: &Meetup) -> String {
    let title = truthy(event.title.as_deref()).unwrap_or(&meetup.name);

    if event.is_cancelled {
        format!("{CANCELLED_TITLE_PREFIX}{title}")
    } else {
        title.to_owned()
    }
}

fn event_content(event: &MeetupEvent) -> String {
    let description = event.description.as_deref().unwrap_or_default();

    match (event.is_cancelled, description) {
        (false, _) => description.to_owned(),
        (true, "") => CANCELLED_CONTENT_NOTICE.to_owned(),
        (true, _) => format!("{CANCELLED_CONTENT_NOTICE}\n\n{description}"),
    }
}

/// PHP's `(string)` cast of a decoded JSON value, for the shapes it reproduces exactly.
fn php_string(value: &Value) -> Result<String, UnsupportedLink> {
    match value {
        Value::Null | Value::Bool(false) => Ok(String::new()),
        Value::Bool(true) => Ok("1".to_owned()),
        Value::String(value) => Ok(value.clone()),
        Value::Number(number) if number.is_i64() || number.is_u64() => Ok(number.to_string()),
        Value::Number(_) => Err(UnsupportedLink("float")),
        Value::Array(_) | Value::Object(_) => Err(UnsupportedLink("array")),
    }
}
