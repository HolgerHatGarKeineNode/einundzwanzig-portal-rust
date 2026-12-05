//! What the meetup pages show of every meetup alike: its contact links, place, logo and next date.

use std::collections::HashMap;

use laravel::db::Builder;
use serde::Serialize;

use crate::models::{AttendanceCounts, Meetup, MeetupEvent};

/// `MeetupLinks`: the contact fields as stored.
#[derive(Serialize)]
pub struct MeetupLinks {
    telegram_link: Option<String>,
    webpage: Option<String>,
    twitter_username: Option<String>,
    matrix_group: Option<String>,
    nostr: Option<String>,
    simplex: Option<String>,
    signal: Option<String>,
}

impl MeetupLinks {
    pub fn of(meetup: &Meetup) -> Self {
        Self {
            telegram_link: meetup.telegram_link.clone(),
            webpage: meetup.webpage.clone(),
            twitter_username: meetup.twitter_username.clone(),
            matrix_group: meetup.matrix_group.clone(),
            nostr: meetup.nostr.clone(),
            simplex: meetup.simplex.clone(),
            signal: meetup.signal.clone(),
        }
    }
}

/// The `City | Country | Region` line of a meetup whose city, country and region are loaded.
pub struct Place {
    pub city: Option<String>,
    pub country: Option<String>,
    pub region: Option<String>,
}

impl Place {
    pub fn of(meetup: &Meetup) -> Self {
        let city = &*meetup.city;

        Self {
            city: Some(city.name.clone()),
            country: Some(city.country.name.clone()),
            region: city.region.as_ref().map(|region| region.name.clone()),
        }
    }
}

/// `Meetup::nextEvent`, the earliest date from now on, over the meetup's dates eager-loaded with
/// `meetup_events.query(upcoming)`.
pub fn next_event(meetup: &Meetup) -> Option<&MeetupEvent> {
    meetup.meetup_events.first()
}

/// The eager load `next_event` reads: one date per meetup, the earliest from now on, the lowest
/// id among dates at the same start (`ofMany(['start' => 'min', 'id' => 'min'])`).
pub fn upcoming(events: Builder<MeetupEvent>) -> Builder<MeetupEvent> {
    events
        .filter(MeetupEvent::start.ge(laravel::now()))
        .order_by(MeetupEvent::start.asc())
        .order_by(MeetupEvent::id.asc())
        .limit(1)
}

/// The counts of every meetup's `next_event`, by event id.
pub async fn next_event_counts<'a>(
    meetups: impl IntoIterator<Item = &'a Meetup>,
) -> laravel::Result<HashMap<i64, AttendanceCounts>> {
    let events: Vec<&MeetupEvent> = meetups.into_iter().filter_map(next_event).collect();

    AttendanceCounts::by_event(&events).await
}

/// The attendee counts where the list rows show them, linked Nostr answers merged in. The PHP
/// accessor hid them as `null` when the meetup keeps its lists private, which `trans_choice`
/// printed as a bare plural; the contract wants a number, so a private list counts 0.
pub fn shown_counts(meetup: &Meetup, event: &MeetupEvent, counts: &HashMap<i64, AttendanceCounts>) -> AttendanceCounts {
    match meetup.attendees_public {
        true => counts.get(&event.id).copied().unwrap_or_default(),
        false => AttendanceCounts::default(),
    }
}
