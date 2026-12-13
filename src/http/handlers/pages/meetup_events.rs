//! `meetups.landingpage-event` and `meetups.landingpage-event-old`: one date with its RSVP lists.
//! The answers themselves are written by `meetup_event_rsvps`; this page only shows them.

use std::collections::HashMap;

use laravel::config::Section;
use laravel::inertia::{self, Page};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use serde::Serialize;

use super::meetup_parts;
use crate::config::services::NostrConfig;
use crate::http::pages::calendar::{self, CalendarStream};
use crate::http::pages::{self, LocalMoment, OsmPlace, Seo, UserCard, Visit, seo};
use crate::localization::trans;
use crate::models::{Attendance, City, Meetup, MeetupEvent, MeetupPolicy, User, display_name};
use crate::nostr::address::{self, AddressState};
use crate::nostr::outbox;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MeetupsEvent {
    seo: Seo,
    meetup: EventMeetup,
    event: EventDetails,
    rsvp_enabled: bool,
    attendees_public: bool,
    can_see_attendees: bool,
    will_show_up: bool,
    perhaps_show_up: bool,
    name: String,
    attendees: Vec<Attendee>,
    might_attendees: Vec<Attendee>,
    /// Nostr RSVPs of keys linked to no account, only counted; 0 when the viewer may not see
    /// the attendees.
    nostr_attendees: usize,
    nostr_might_attendees: usize,
    rsvp_url: String,
    calendar: CalendarStream,
}

#[derive(Serialize)]
struct EventMeetup {
    id: i64,
    name: String,
    slug: String,
    url: String,
    logo: Option<String>,
    city: Option<String>,
    country: Option<String>,
}

#[derive(Serialize)]
struct EventDetails {
    #[serde(flatten)]
    place: OsmPlace,
    id: i64,
    start: LocalMoment,
    /// The event's own title; the page heads an untitled event with the meetup's name.
    title: Option<String>,
    description: Option<String>,
    link: Option<String>,
    recurrence_group: Option<String>,
    osm_lat: Option<f64>,
    osm_lon: Option<f64>,
    #[serde(rename = "nostrAddress")]
    nostr_address: Option<AddressState>,
}

#[derive(Serialize)]
struct Attendee {
    id: i64,
    user: Option<UserCard>,
    name: String,
}

/// The `{meetup:slug}` segment is not checked: the PHP route bound only the date.
pub async fn show(meetup_event: MeetupEvent, nostr: Section<NostrConfig>, request: Request) -> laravel::Result<Page> {
    let visit = Visit::of(&request).await?;
    let event = meetup_event;
    let mut meetup = Meetup::find_or_fail(event.meetup_id).await?;
    meetup
        .load((Meetup::city.with((City::country, City::region)), Meetup::logo))
        .await?;
    let can_see_attendees = meetup.attendees_public || request.can(MeetupPolicy::update, &meetup).await?;

    // `getUserIdentifier()`, closed with the separator so `id_1` does not match `id_12|…`.
    let identifier = match &visit.user {
        Some(user) => format!("id_{}|", user.id),
        None => format!("anon_{}|", request.session()?.id()),
    };
    // The portal lists with the Nostr RSVPs of linked accounts merged in.
    let attendance = Attendance::of(&event).await?;
    let attendees = strings(attendance.attendee_entries());
    let might_attendees = strings(attendance.might_attendee_entries());
    let own_yes = own_answer(&attendees, &identifier);
    let own_maybe = own_answer(&might_attendees, &identifier);
    let name = own_maybe
        .or(own_yes)
        .map(str::to_owned)
        .or_else(|| visit.user.as_ref().and_then(User::display_name))
        .unwrap_or_default();

    let url = visit.url(&format!("meetup/{}", meetup.slug));
    let place = meetup_parts::Place::of(&meetup);
    let degrees = |value: &Option<Decimal>| value.as_ref().and_then(Decimal::to_f64);

    Ok(inertia::render(
        "Meetups/Event",
        MeetupsEvent {
            seo: Seo::new(&visit, seo::MEETUPS_LANDINGPAGE)
                .await?
                .about(event.display_title(&meetup), meetup.intro.as_deref())
                .with_external_image(meetup.logo_url().await?),
            rsvp_enabled: meetup.rsvp_enabled,
            attendees_public: meetup.attendees_public,
            can_see_attendees,
            will_show_up: own_yes.is_some(),
            perhaps_show_up: own_maybe.is_some(),
            name,
            attendees: if can_see_attendees {
                attendee_cards(&attendees).await?
            } else {
                Vec::new()
            },
            might_attendees: if can_see_attendees {
                attendee_cards(&might_attendees).await?
            } else {
                Vec::new()
            },
            nostr_attendees: if can_see_attendees {
                attendance.nostr_attendees()
            } else {
                0
            },
            nostr_might_attendees: if can_see_attendees {
                attendance.nostr_might_attendees()
            } else {
                0
            },
            rsvp_url: format!("{url}/event/{}/rsvp", event.id),
            calendar: calendar::stream(&visit, Some(meetup.id)).await?,
            event: EventDetails {
                place: OsmPlace::of_meetup_date(&event),
                id: event.id,
                start: LocalMoment::of(event.start),
                title: event.own_title().map(str::to_owned),
                description: event.description.clone(),
                link: event.link.clone(),
                recurrence_group: event.recurrence_group.map(|group| group.to_string()),
                osm_lat: degrees(&event.osm_lat),
                osm_lon: degrees(&event.osm_lon),
                nostr_address: address::state(
                    event.nostr_coordinate.as_deref(),
                    meetup.nostr_publishing_enabled,
                    outbox::cached_write_relays(nostr.publisher(), nostr.relays()).await,
                ),
            },
            meetup: EventMeetup {
                id: meetup.id,
                name: meetup.name.clone(),
                slug: meetup.slug.clone(),
                logo: pages::thumb(&meetup.logo).await?,
                city: place.city,
                country: place.country,
                url,
            },
        },
    ))
}

/// The `id_<user>|name` and `anon_<session>|name` answers that are text.
fn strings(entries: Vec<serde_json::Value>) -> Vec<String> {
    entries
        .into_iter()
        .filter_map(|value| value.as_str().map(str::to_owned))
        .collect()
}

/// The name of the viewer's own answer in `list`, when there is one.
fn own_answer<'a>(list: &'a [String], identifier: &str) -> Option<&'a str> {
    list.iter()
        .find(|entry| entry.starts_with(identifier))
        .map(|entry| entry_name(entry))
}

/// `str($value)->after('|')`: the whole entry when it has no separator.
fn entry_name(entry: &str) -> &str {
    entry.split_once('|').map_or(entry, |(_, name)| name)
}

/// `mapAttendees()`: guests count as `-1`, users carry their card when the account still exists.
/// Every name is a display name, so an address typed or stored as a name never reaches the page.
async fn attendee_cards(list: &[String]) -> laravel::Result<Vec<Attendee>> {
    let anonymous = trans("Anonym").await?;
    let ids: Vec<i64> = list.iter().map(|entry| attendee_id(entry)).collect();
    let users: HashMap<i64, User> = User::query()
        .filter(User::id.is_in(ids.iter().copied().filter(|id| *id > 0)))
        .get()
        .await?
        .into_iter()
        .map(|user| (user.id, user))
        .collect();

    let mut cards = Vec::with_capacity(list.len());
    for (entry, id) in list.iter().zip(ids) {
        let user = match users.get(&id) {
            Some(user) => Some(UserCard::of_other(user, &anonymous).await?),
            None => None,
        };
        cards.push(Attendee {
            id,
            user,
            name: display_name(entry_name(entry)).unwrap_or_else(|| anonymous.clone()),
        });
    }
    Ok(cards)
}

/// The user id in an entry: `-1` for a guest's `anon_…`, `0` when nothing parses.
fn attendee_id(entry: &str) -> i64 {
    if entry.contains("anon_") {
        return -1;
    }
    let before = entry.split_once('|').map_or(entry, |(before, _)| before);
    let after = before.split_once("id_").map_or(before, |(_, id)| id);
    crate::php::int(after).unwrap_or(0)
}
