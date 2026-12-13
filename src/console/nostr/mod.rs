mod nip52;
mod notes;
mod rebroadcast;
mod relay_list;
mod rsvps;
mod whoami;

use std::collections::HashMap;

use laravel::console::{Console, command};
use laravel::db::Condition;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::config::services::NostrConfig;
use crate::login::nostr_profile::FetchNostrProfile;
use crate::models::{City, Meetup, MeetupEvent};
use crate::nostr::{Payload, calendar};
use crate::php;

const SUCCESS: u8 = 0;
const FAILURE: u8 = 1;
/// Symfony's `Command::INVALID`, for a model the command doesn't know.
const INVALID: u8 = 2;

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
    let meetups = Meetup::query()
        .with(Meetup::city.with((City::country, City::region)))
        .order_by(Meetup::id)
        .get()
        .await?;
    let events = MeetupEvent::query()
        .filter(MeetupEvent::nostr_coordinate.is_not_null())
        .order_by(MeetupEvent::id)
        .get()
        .await?;

    let calendar_meetups: HashMap<i64, calendar::Meetup> = meetups
        .iter()
        .map(|meetup| (meetup.id, calendar_meetup(meetup)))
        .collect();
    let horizon = laravel::config().section::<NostrConfig>().horizon_days();
    let event_coordinates = event_coordinates(&events, horizon);

    let mut meetup_tally = Tally::default();
    for meetup in meetups.iter().filter(|meetup| meetup.nostr_coordinate.is_some()) {
        let coordinates = event_coordinates.get(&meetup.id).map_or(&[][..], Vec::as_slice);
        let payload = calendar::meetup_payload(&calendar_meetups[&meetup.id], coordinates);
        let fingerprint = meetup_tally.record(meetup.id, Some(payload), meetup.nostr_payload_hash.as_deref());
        console.verbose(format!("meetups {} {fingerprint}", meetup.id));
    }

    let mut event_tally = Tally::default();
    for event in &events {
        let payload = calendar_meetups.get(&event.meetup_id).and_then(|meetup| {
            let pubkey = event
                .nostr_coordinate
                .as_deref()
                .and_then(|coordinate| coordinate.split(':').nth(1));
            let calendar_event = calendar_event(event).ok()?;

            Some(calendar::meetup_event_payload(
                &calendar_event,
                meetup,
                pubkey.unwrap_or_default(),
            ))
        });
        let fingerprint = event_tally.record(event.id, payload, event.nostr_payload_hash.as_deref());
        console.verbose(format!("meetup_events {} {fingerprint}", event.id));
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

/// Queue a copy of the Nostr name and photo onto every user with an npub.
#[command("nostr:sync-nostr-profiles")]
async fn sync_profiles() -> laravel::Result<()> {
    FetchNostrProfile::for_everyone().dispatch().await?;

    Ok(())
}

/// The published upcoming event coordinates of each meetup, ordered by start as the PHP app lists
/// them in a calendar.
fn event_coordinates(events: &[MeetupEvent], horizon_days: i64) -> HashMap<i64, Vec<String>> {
    let now = laravel::now();
    let end = (now.clone() + horizon_days.days()).timestamp();
    let now = now.timestamp();
    let mut by_meetup: HashMap<i64, Vec<&MeetupEvent>> = HashMap::new();
    for event in events.iter().filter(|event| event.start > now && event.start <= end) {
        by_meetup.entry(event.meetup_id).or_default().push(event);
    }

    by_meetup
        .into_iter()
        .map(|(meetup_id, mut events)| {
            events.sort_by_key(|event| (event.start, event.id));
            let coordinates = events
                .iter()
                .filter_map(|event| event.nostr_coordinate.clone())
                .collect();
            (meetup_id, coordinates)
        })
        .collect()
}

/// `NostrCalendarHorizon::constrain`: a date after now and no later than the horizon's end.
fn upcoming(config: &NostrConfig) -> Condition {
    let now = laravel::now();
    let end = now.clone() + config.horizon_days().days();

    MeetupEvent::start.gt(now) & MeetupEvent::start.le(end)
}

fn calendar_meetup(meetup: &Meetup) -> calendar::Meetup {
    let city = &*meetup.city;
    let region = (*city.region).as_ref().map(|region| calendar::Region {
        name: region.name.clone(),
        code: region.code.clone(),
    });

    calendar::Meetup {
        id: meetup.id,
        name: meetup.name.clone(),
        intro: meetup.intro.clone(),
        webpage: meetup.webpage.clone(),
        telegram_link: meetup.telegram_link.clone(),
        twitter_username: meetup.twitter_username.clone(),
        nostr: meetup.nostr.clone(),
        city: calendar::City {
            name: city.name.clone(),
            latitude: city.latitude,
            longitude: city.longitude,
            region,
            country: calendar::Country {
                name: city.country.name.clone(),
                code: city.country.code.clone(),
            },
        },
    }
}

fn calendar_event(event: &MeetupEvent) -> Result<calendar::MeetupEvent, calendar::UnsupportedLink> {
    let position = |degrees: &Option<Decimal>| degrees.as_ref().and_then(Decimal::to_f64);

    Ok(calendar::MeetupEvent {
        id: event.id,
        title: event.title.clone(),
        description: event.description.clone(),
        start: unix_seconds(event.start),
        end: event.end.map(unix_seconds),
        is_cancelled: event.cancelled_at.is_some(),
        location: event.location.clone(),
        osm_name: event.osm_name.clone(),
        osm_position: position(&event.osm_lat).zip(position(&event.osm_lon)),
        links: calendar::link_urls(event.links.as_ref(), event.link.as_deref())?,
    })
}

/// Carbon's `timestamp`, which floors; Jiff's `as_second` truncates toward zero instead.
fn unix_seconds(at: Timestamp) -> i64 {
    at.as_microsecond().div_euclid(1_000_000)
}

/// The model's `NormalizesText` on save: the name squished, kept even when empty because it is
/// required, and the intro as prose.
fn normalised_meetup_text(meetup: &Meetup) -> (String, Option<String>) {
    (meetup.name.squish(), normalised_prose(meetup.intro.as_deref()))
}

/// `TextNormalizer::prose` as `NormalizesText` applies it: trimmed, and null only when trimming
/// changed it to nothing, so a stored empty string stays one.
fn normalised_prose(text: Option<&str>) -> Option<String> {
    let text = text?;
    let clean = php::without_line_separators(text);
    let clean = php::trim(&clean);
    if clean == text || !clean.is_empty() {
        return Some(clean.to_owned());
    }

    None
}

impl Tally {
    /// Count one record and return its recomputed fingerprint, or `unsupported` when it cannot be rebuilt.
    fn record(&mut self, id: i64, payload: Option<Payload>, stored: Option<&str>) -> String {
        self.checked += 1;
        let Some(payload) = payload else {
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
