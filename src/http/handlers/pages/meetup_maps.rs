//! `meetups.map`, `meetups.map-world` and `meetups.map-region`: the meetups as map markers.

use std::collections::HashMap;

use laravel::db::{self, col};
use laravel::inertia::{self, Page};
use laravel::prelude::*;
use serde::Serialize;

use super::meetup_parts::{self, MeetupLinks};
use crate::http::pages::choosers::{self, RegionChooser};
use crate::http::pages::{LocalMoment, OsmPlace, Seo, Visit, country_is, seo};
use crate::models::{AttendanceCounts, City, Meetup};

/// Where the PHP map centred a country without coordinates: the middle of Germany.
const FALLBACK_CENTER: Center = Center {
    latitude: 51.165691,
    longitude: 10.451526,
};
const WORLD_CENTER: Center = Center {
    latitude: 20.0,
    longitude: 10.0,
};

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Scope {
    Country,
    World,
    Region,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MeetupsMap {
    seo: Seo,
    scope: Scope,
    center: Center,
    zoom: u8,
    region_chooser: Option<RegionChooser>,
    meetups: Vec<MapMeetup>,
}

#[derive(Clone, Copy, Serialize)]
struct Center {
    latitude: f64,
    longitude: f64,
}

#[derive(Serialize)]
struct MapMeetup {
    #[serde(flatten)]
    links: MeetupLinks,
    id: i64,
    name: String,
    slug: String,
    url: String,
    is_active: bool,
    latitude: f64,
    longitude: f64,
    last_event_at: Option<LocalMoment>,
    intro: Option<String>,
    next_event: Option<MapEvent>,
}

#[derive(Serialize)]
struct MapEvent {
    #[serde(flatten)]
    place: OsmPlace,
    url: String,
    start: LocalMoment,
    /// The event's own title; the popup names the meetup already.
    title: Option<String>,
    attendees: usize,
    might_attendees: usize,
}

/// A row of `lc_countries_coordinates`, which stores its degrees as text.
#[derive(db::FromRow)]
struct Coordinates {
    latitude: Option<String>,
    longitude: Option<String>,
}

pub async fn show(request: Request) -> laravel::Result<Page> {
    map(request, Scope::Country).await
}

pub async fn world(request: Request) -> laravel::Result<Page> {
    map(request, Scope::World).await
}

pub async fn region(request: Request) -> laravel::Result<Page> {
    map(request, Scope::Region).await
}

async fn map(request: Request, scope: Scope) -> laravel::Result<Page> {
    let visit = Visit::of(&request).await?;
    let region = visit.region().await?;

    let mut meetups = Meetup::query().with((
        Meetup::city.with(City::country),
        Meetup::meetup_events.query(meetup_parts::upcoming),
    ));
    if scope != Scope::World {
        meetups = meetups.has_where(Meetup::city, City::country.exists_where(country_is(&visit.country)));
    }
    if let Some(region) = &region {
        meetups = meetups.has_where(Meetup::city, City::region_id.eq(region.id));
    }
    let meetups = meetups.order_by(Meetup::id.asc()).get().await?;
    let counts = meetup_parts::next_event_counts(&meetups).await?;
    let markers = meetups.iter().map(|meetup| marker(meetup, &counts)).collect();

    Ok(inertia::render(
        "Meetups/Map",
        MeetupsMap {
            seo: Seo::new(&visit, seo::MEETUPS_MAP).await?,
            scope,
            center: match scope {
                Scope::World => WORLD_CENTER,
                Scope::Country | Scope::Region => country_center(&visit.country).await?,
            },
            // The PHP map zoomed in only on `meetups.map`; the region map opened at world zoom too.
            zoom: if scope == Scope::Country { 6 } else { 3 },
            region_chooser: choosers::region_chooser(&visit, "map").await?,
            meetups: markers,
        },
    ))
}

/// The meetup's popup links go to its own country, not the map's.
fn marker(meetup: &Meetup, counts: &HashMap<i64, AttendanceCounts>) -> MapMeetup {
    let city = &*meetup.city;
    let url = crate::http::url::to(&format!("{}/meetup/{}", city.country.code, meetup.slug));
    let next_event = meetup_parts::next_event(meetup).map(|event| {
        let counts = meetup_parts::shown_counts(meetup, event, counts);
        MapEvent {
            url: format!("{url}/event/{}", event.id),
            start: LocalMoment::of(event.start),
            title: event.own_title().map(str::to_owned),
            attendees: counts.attendees,
            might_attendees: counts.might_attendees,
            place: OsmPlace::of_meetup_date(event),
        }
    });

    MapMeetup {
        links: MeetupLinks::of(meetup),
        id: meetup.id,
        name: meetup.name.clone(),
        slug: meetup.slug.clone(),
        url,
        is_active: meetup.is_active,
        latitude: city.latitude,
        longitude: city.longitude,
        last_event_at: meetup.last_event_at.map(LocalMoment::of),
        intro: meetup.intro.clone(),
        next_event,
    }
}

/// The country's coordinates from the lwwcas country data, as the PHP map read them.
async fn country_center(code: &str) -> laravel::Result<Center> {
    let coordinates: Option<Coordinates> = db::table("lc_countries_coordinates")
        .join(
            "lc_countries",
            col("lc_countries.id").eq(col("lc_countries_coordinates.lc_country_id")),
        )
        .filter(col("lc_countries.iso_alpha_2").eq(code.to_uppercase()))
        .order_by(col("lc_countries_coordinates.id"))
        .select([
            "lc_countries_coordinates.latitude",
            "lc_countries_coordinates.longitude",
        ])
        .first()
        .await?;
    let degrees = |value: Option<String>| value.and_then(|value| crate::php::numeric(&value));

    Ok(match coordinates {
        Some(Coordinates { latitude, longitude }) => Center {
            latitude: degrees(latitude).unwrap_or(FALLBACK_CENTER.latitude),
            longitude: degrees(longitude).unwrap_or(FALLBACK_CENTER.longitude),
        },
        None => FALLBACK_CENTER,
    })
}
