use laravel::prelude::*;
use serde::Serialize;
use serde_json::Value;

use crate::models::{City, Meetup, MeetupEvent};
use crate::nostr::address;
use crate::php;

/// The PHP app's `MobileMeetupListController`: the map's meetups, those with an upcoming date
/// first and soonest first, the rest by name.
pub async fn index() -> laravel::Result<Json<Vec<MobileMeetup>>> {
    let meetups = Meetup::query()
        .filter(Meetup::visible_on_map.eq(true))
        .with((
            Meetup::city.with(City::country),
            Meetup::logo,
            Meetup::meetup_events.query(|events| {
                events
                    .filter(MeetupEvent::start.ge(laravel::now()))
                    .order_by(MeetupEvent::start)
                    .order_by(MeetupEvent::id)
                    .limit(1)
            }),
        ))
        .get()
        .await?;

    let mut list = Vec::with_capacity(meetups.len());
    for meetup in &meetups {
        list.push(MobileMeetup::new(meetup).await?);
    }
    // PHP sorts by the string `"<no date>|<start>|<lowercase name>"`, stable on ties.
    list.sort_by_cached_key(|meetup| {
        let start = meetup.sort_start.as_deref();
        format!(
            "{}|{}|{}",
            u8::from(start.is_none()),
            start.unwrap_or_default(),
            meetup.name.to_lowercase()
        )
    });

    Ok(Json(list))
}

#[derive(Serialize)]
pub struct MobileMeetup {
    id: i64,
    name: String,
    slug: String,
    city: String,
    country: String,
    latitude: Value,
    longitude: Value,
    logo: Option<String>,
    next_event_start: Option<String>,
    next_event_start_iso: Option<String>,
    next_event_nostr_address: Option<String>,
    /// The subquery's raw `Y-m-d H:i:s` text, which PHP sorts by.
    #[serde(skip)]
    sort_start: Option<String>,
}

impl MobileMeetup {
    async fn new(meetup: &Meetup) -> laravel::Result<Self> {
        let city = &*meetup.city;
        let next_event = meetup.meetup_events.first();
        let next = next_event.map(|event| event.start);
        let logo = match &*meetup.logo {
            Some(logo) => Some(logo.url().await?),
            None => None,
        };

        Ok(Self {
            id: meetup.id,
            name: meetup.name.clone(),
            slug: meetup.slug.clone(),
            city: city.name.clone(),
            country: city.country.code.to_uppercase(),
            latitude: php::json::float(city.latitude),
            longitude: php::json::float(city.longitude),
            logo,
            next_event_start: next.as_ref().map(php::date::minute),
            next_event_start_iso: next.as_ref().map(php::date::iso8601),
            next_event_nostr_address: next_event
                .and_then(|event| address::time_based_event_coordinate(event.nostr_coordinate.as_deref())),
            sort_start: next.as_ref().map(php::date::sql),
        })
    }
}
