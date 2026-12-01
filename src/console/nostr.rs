use std::collections::HashMap;

use laravel::console::{Console, command};
use laravel::db;

use crate::support::nostr::Payload;
use crate::support::nostr::calendar::{self, City, Country, Meetup, MeetupEvent, Region, UnsupportedLink};

#[derive(db::FromRow)]
struct MeetupRow {
    id: i64,
    name: String,
    intro: Option<String>,
    webpage: Option<String>,
    telegram_link: Option<String>,
    twitter_username: Option<String>,
    nostr: Option<String>,
    nostr_coordinate: Option<String>,
    nostr_payload_hash: Option<String>,
    city_name: String,
    latitude: f64,
    longitude: f64,
    region_name: Option<String>,
    region_code: Option<String>,
    country_name: String,
    country_code: String,
}

#[derive(db::FromRow)]
struct EventRow {
    id: i64,
    meetup_id: i64,
    title: Option<String>,
    description: Option<String>,
    start: i64,
    end: Option<i64>,
    is_cancelled: bool,
    location: Option<String>,
    osm_name: Option<String>,
    osm_lat: Option<f64>,
    osm_lon: Option<f64>,
    links: Option<String>,
    link: Option<String>,
    nostr_coordinate: String,
    nostr_payload_hash: Option<String>,
}

#[derive(db::FromRow)]
struct EventCoordinate {
    meetup_id: i64,
    nostr_coordinate: String,
}

#[derive(Default)]
struct Tally {
    checked: u64,
    matches: u64,
    missing_hashes: Vec<i64>,
    mismatches: Vec<i64>,
    unsupported: Vec<i64>,
}

/// Rebuild the NIP-52 payload of every published meetup and meetup event and compare its fingerprint with the stored one.
#[command("nostr:verify-fingerprints")]
async fn verify(console: &mut Console) -> laravel::Result<u8> {
    let meetup_rows = db::query!(
        "SELECT m.id, m.name, m.intro, m.webpage, m.telegram_link, m.twitter_username, m.nostr,
            m.nostr_coordinate, m.nostr_payload_hash,
            c.name AS city_name, c.latitude, c.longitude,
            r.name AS region_name, r.code AS region_code,
            co.name AS country_name, co.code AS country_code
        FROM meetups m
        JOIN cities c ON c.id = m.city_id
        JOIN countries co ON co.id = c.country_id
        LEFT JOIN regions r ON r.id = c.region_id
        ORDER BY m.id"
    )
    .select_as::<MeetupRow>()
    .await?;
    let event_rows = db::query!(
        "SELECT id, meetup_id, title, description,
            EXTRACT(EPOCH FROM start)::bigint AS start, EXTRACT(EPOCH FROM \"end\")::bigint AS \"end\",
            cancelled_at IS NOT NULL AS is_cancelled, location, osm_name,
            osm_lat::float8 AS osm_lat, osm_lon::float8 AS osm_lon, links::text AS links, link,
            nostr_coordinate, nostr_payload_hash
        FROM meetup_events
        WHERE nostr_coordinate IS NOT NULL
        ORDER BY id"
    )
    .select_as::<EventRow>()
    .await?;
    let coordinates = db::query!(
        "SELECT meetup_id, nostr_coordinate FROM meetup_events
        WHERE nostr_coordinate IS NOT NULL
        ORDER BY meetup_id, start, id"
    )
    .select_as::<EventCoordinate>()
    .await?;

    let mut event_coordinates: HashMap<i64, Vec<String>> = HashMap::new();
    for coordinate in coordinates {
        event_coordinates
            .entry(coordinate.meetup_id)
            .or_default()
            .push(coordinate.nostr_coordinate);
    }

    let meetups: HashMap<i64, Meetup> = meetup_rows.iter().map(|row| (row.id, meetup(row))).collect();

    let mut meetup_tally = Tally::default();
    for row in meetup_rows.iter().filter(|row| row.nostr_coordinate.is_some()) {
        let coordinates = event_coordinates.get(&row.id).map_or(&[][..], Vec::as_slice);
        let payload = calendar::meetup_payload(&meetups[&row.id], coordinates);
        let fingerprint = meetup_tally.record(row.id, Ok(payload), row.nostr_payload_hash.as_deref());
        console.verbose(format!("meetups {} {fingerprint}", row.id));
    }

    let mut event_tally = Tally::default();
    for row in &event_rows {
        let payload = meetup_event(row).map(|event| {
            let pubkey = row.nostr_coordinate.split(':').nth(1).unwrap_or_default();
            calendar::meetup_event_payload(&event, &meetups[&row.meetup_id], pubkey)
        });
        let fingerprint = event_tally.record(row.id, payload, row.nostr_payload_hash.as_deref());
        console.verbose(format!("meetup_events {} {fingerprint}", row.id));
    }

    let tallies = [("meetups", &meetup_tally), ("meetup_events", &event_tally)];
    console.table(
        [
            "Model",
            "Checked",
            "Matched",
            "Mismatched",
            "No stored hash",
            "Unsupported",
        ],
        tallies.map(|(model, tally)| {
            [
                model.to_owned(),
                tally.checked.to_string(),
                tally.matches.to_string(),
                tally.mismatches.len().to_string(),
                tally.missing_hashes.len().to_string(),
                tally.unsupported.len().to_string(),
            ]
        }),
    );
    for (model, tally) in tallies {
        tally.list(console, model);
    }

    Ok(u8::from(!(meetup_tally.is_clean() && event_tally.is_clean())))
}

fn meetup(row: &MeetupRow) -> Meetup {
    let region = row
        .region_name
        .clone()
        .zip(row.region_code.clone())
        .map(|(name, code)| Region { name, code });

    Meetup {
        id: row.id,
        name: row.name.clone(),
        intro: row.intro.clone(),
        webpage: row.webpage.clone(),
        telegram_link: row.telegram_link.clone(),
        twitter_username: row.twitter_username.clone(),
        nostr: row.nostr.clone(),
        city: City {
            name: row.city_name.clone(),
            latitude: row.latitude,
            longitude: row.longitude,
            region,
            country: Country {
                name: row.country_name.clone(),
                code: row.country_code.clone(),
            },
        },
    }
}

fn meetup_event(row: &EventRow) -> Result<MeetupEvent, UnsupportedLink> {
    let links = row
        .links
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|_| UnsupportedLink("document that does not parse"))?;
    Ok(MeetupEvent {
        id: row.id,
        title: row.title.clone(),
        description: row.description.clone(),
        start: row.start,
        end: row.end,
        is_cancelled: row.is_cancelled,
        location: row.location.clone(),
        osm_name: row.osm_name.clone(),
        osm_position: row.osm_lat.zip(row.osm_lon),
        links: calendar::link_urls(links.as_ref(), row.link.as_deref())?,
    })
}

impl Tally {
    /// Count one record and return its recomputed fingerprint, or `unsupported`.
    fn record(&mut self, id: i64, payload: Result<Payload, UnsupportedLink>, stored: Option<&str>) -> String {
        self.checked += 1;
        let Ok(payload) = payload else {
            self.unsupported.push(id);
            return "unsupported".to_owned();
        };

        let fingerprint = payload.fingerprint();
        match stored {
            None => self.missing_hashes.push(id),
            Some(stored) if stored == fingerprint => self.matches += 1,
            Some(_) => self.mismatches.push(id),
        }

        fingerprint
    }

    fn list(&self, console: &mut Console, model: &str) {
        for (label, ids) in [
            ("mismatched", &self.mismatches),
            ("without a stored hash", &self.missing_hashes),
            ("unsupported", &self.unsupported),
        ] {
            if !ids.is_empty() {
                let ids: Vec<String> = ids.iter().map(i64::to_string).collect();
                console.line(format!("{model} {label}: {}", ids.join(", ")));
            }
        }
    }

    fn is_clean(&self) -> bool {
        self.mismatches.is_empty() && self.missing_hashes.is_empty() && self.unsupported.is_empty()
    }
}
