use std::collections::HashSet;

use laravel::prelude::*;
use serde::Serialize;
use serde_json::Value;

use crate::http::handlers::has_query_param;
use crate::http::secure_url;
use crate::models::{City, Meetup, MeetupEvent};
use crate::services::verein;

/// The meetups on the community map, shaped exactly as the PHP app's `MeetupMapController`.
pub async fn index(request: Request) -> laravel::Result<Json<Vec<MapMeetup>>> {
    let with_intro = has_query_param(&request, "withIntro");
    let with_logos = has_query_param(&request, "withLogos");
    let gated: HashSet<i64> = verein::gated_meetup_ids().await?.into_iter().collect();

    // No ORDER BY, as in PHP: the map shows the rows in the order PostgreSQL returns them.
    let meetups = Meetup::query()
        .filter(Meetup::visible_on_map.eq(true))
        .with((
            Meetup::city.with(City::country),
            Meetup::meetup_events.query(|events| {
                events
                    .filter(MeetupEvent::start.ge(laravel::now()))
                    .order_by(MeetupEvent::start)
                    .limit(1)
            }),
        ))
        .when(with_logos, |query| query.with(Meetup::logo))
        .get()
        .await?;

    let mut map = Vec::with_capacity(meetups.len());

    for meetup in meetups {
        let logo = if with_logos {
            Some(match &*meetup.logo {
                Some(media) => media.url().await?,
                None => secure_url("img/domains/de-DE.jpg"),
            })
        } else {
            None
        };

        let has_room = gated.contains(&meetup.id);
        map.push(MapMeetup::new(meetup, has_room, with_intro, logo));
    }

    Ok(Json(map))
}

#[derive(Serialize)]
pub struct MapMeetup {
    id: i64,
    has_room: bool,
    name: String,
    #[serde(rename = "portalLink")]
    portal_link: String,
    url: Option<String>,
    top: Value,
    left: Value,
    country: String,
    state: Value,
    city: String,
    longitude: Value,
    latitude: Value,
    twitter_username: Option<String>,
    website: Option<String>,
    simplex: Option<String>,
    signal: Option<String>,
    nostr: Option<String>,
    rsvp_enabled: bool,
    attendees_public: bool,
    next_event: Option<NextEvent>,
    intro: Option<String>,
    logo: Option<String>,
}

#[derive(Serialize)]
pub struct NextEvent {
    id: i64,
    start: String,
    #[serde(rename = "portalLink")]
    portal_link: String,
    location: Option<String>,
    osm_name: Option<String>,
    osm_type: Option<String>,
    osm_id: Option<i64>,
    osm_address: Option<String>,
    description: Option<String>,
    link: Option<String>,
    attendees: Option<usize>,
    might_attendees: Option<usize>,
    nostr_note: String,
}

impl MapMeetup {
    fn new(meetup: Meetup, has_room: bool, with_intro: bool, logo: Option<String>) -> Self {
        let city = &*meetup.city;
        let country = &*city.country;
        let portal_link = secure_url(&format!("{}/meetup/{}", country.code, meetup.slug));
        let github = |key: &str| {
            meetup
                .github_data
                .as_ref()
                .and_then(|data| data.get(key))
                .map_or(Value::Null, php_json)
        };
        let next_event = meetup
            .meetup_events
            .first()
            .map(|event| NextEvent::new(event, &portal_link, meetup.attendees_public));

        Self {
            id: meetup.id,
            has_room,
            portal_link,
            url: meetup.telegram_link.clone().or_else(|| meetup.webpage.clone()),
            top: github("top"),
            left: github("left"),
            country: country.code.to_uppercase(),
            state: github("state"),
            city: city.name.clone(),
            longitude: php_float(city.longitude),
            latitude: php_float(city.latitude),
            next_event,
            intro: if with_intro { meetup.intro.clone() } else { None },
            logo,
            name: meetup.name,
            twitter_username: meetup.twitter_username,
            website: meetup.webpage,
            simplex: meetup.simplex,
            signal: meetup.signal,
            nostr: meetup.nostr,
            rsvp_enabled: meetup.rsvp_enabled,
            attendees_public: meetup.attendees_public,
        }
    }
}

impl NextEvent {
    fn new(event: &MeetupEvent, meetup_link: &str, attendees_public: bool) -> Self {
        let count = |entries: &Option<Value>| attendees_public.then(|| MeetupEvent::count_of(entries.as_ref()));

        Self {
            id: event.id,
            // Carbon's JSON form; `start` is a timestamp(0) column, so the microseconds are always zero.
            start: event.start.format("%Y-%m-%dT%H:%M:%S.000000Z"),
            portal_link: format!("{meetup_link}/event/{}", event.id),
            location: event.location.clone(),
            osm_name: event.osm_name.clone(),
            osm_type: event.osm_type.clone(),
            osm_id: event.osm_id,
            osm_address: event.osm_address.clone(),
            description: event.description.clone(),
            link: event.link.clone(),
            attendees: count(&event.attendees),
            might_attendees: count(&event.might_attendees),
            nostr_note: event.nostr_note().to_owned(),
        }
    }
}

/// PHP's `json_encode` writes a float without a fractional part as an integer (`13`, not `13.0`).
fn php_float(value: f64) -> Value {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        Value::from(value as i64)
    } else {
        Value::from(value)
    }
}

/// A decoded JSON column re-encoded the way PHP's `json_decode` + `json_encode` round trip does.
fn php_json(value: &Value) -> Value {
    match value {
        Value::Number(number) if number.is_f64() => number.as_f64().map_or(Value::Null, php_float),
        Value::Array(list) => list.iter().map(php_json).collect(),
        Value::Object(map) => map.iter().map(|(key, value)| (key.clone(), php_json(value))).collect(),
        other => other.clone(),
    }
}
