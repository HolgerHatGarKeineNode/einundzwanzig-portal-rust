//! What the meetup pages show of every meetup alike: its contact links, place, logo and next date.

use laravel::db::Builder;
use serde::Serialize;

use crate::models::{Meetup, MeetupEvent};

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

/// An attendee count where the list rows show one. The PHP accessor hid it as `null` when the
/// meetup keeps its lists private, which `trans_choice` printed as a bare plural; the contract
/// wants a number, so a private list counts 0.
pub fn shown_count(meetup: &Meetup, entries: Option<&serde_json::Value>) -> usize {
    if meetup.attendees_public {
        MeetupEvent::count_of(entries)
    } else {
        0
    }
}
