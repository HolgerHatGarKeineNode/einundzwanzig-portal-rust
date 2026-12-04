//! `meetups.landingpage`: one meetup with its upcoming dates.

use laravel::config::Section;
use laravel::inertia::{self, Page};
use laravel::prelude::*;
use serde::Serialize;

use super::meetup_parts::{self, MeetupLinks};
use crate::config::services::NostrConfig;
use crate::http::pages::calendar::{self, CalendarStream};
use crate::http::pages::{self, LocalMoment, OsmPlace, Seo, Visit, markdown, seo};
use crate::models::{AttendanceCounts, City, Meetup, MeetupEvent, MeetupPolicy};
use crate::nostr::address::{self, AddressState};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MeetupsLandingpage {
    seo: Seo,
    meetup: LandingMeetup,
    events: Vec<UpcomingEvent>,
    lead_by_me: bool,
    edit_url: Option<String>,
    create_event_url: Option<String>,
    /// The PHP page's notice that the dates go out on Nostr, for those who can switch it off.
    nostr_publishing_notice: bool,
    calendar: CalendarStream,
}

#[derive(Serialize)]
struct LandingMeetup {
    #[serde(flatten)]
    links: MeetupLinks,
    id: i64,
    name: String,
    slug: String,
    logo: Option<String>,
    city: Option<String>,
    country: Option<String>,
    intro_html: Option<String>,
    community: Option<String>,
    latitude: Option<f64>,
    longitude: Option<f64>,
    #[serde(rename = "nostrAddress")]
    nostr_address: Option<AddressState>,
}

#[derive(Serialize)]
struct UpcomingEvent {
    #[serde(flatten)]
    place: OsmPlace,
    id: i64,
    url: String,
    start: LocalMoment,
    description: Option<String>,
    recurrence_group: Option<String>,
    attendees: Option<usize>,
    might_attendees: Option<usize>,
    nostr_attendees: Option<usize>,
    nostr_might_attendees: Option<usize>,
    edit_url: Option<String>,
    delete_url: Option<String>,
}

pub async fn show(mut meetup: Meetup, nostr: Section<NostrConfig>, request: Request) -> laravel::Result<Page> {
    let visit = Visit::of(&request).await?;
    meetup
        .load((
            Meetup::city.with((City::country, City::region)),
            Meetup::logo,
            Meetup::leaders,
        ))
        .await?;
    let lead_by_me = match &visit.user {
        Some(user) => meetup.is_leader(user).await?,
        None => false,
    };
    let may_update = request.can(MeetupPolicy::update, &meetup).await?;
    // `Meetup::attendeesVisibleTo`.
    let can_see_attendees = meetup.attendees_public || may_update;

    let dates = MeetupEvent::query()
        .filter(MeetupEvent::meetup_id.eq(meetup.id) & MeetupEvent::start.ge(laravel::now()))
        .order_by(MeetupEvent::start.asc())
        .get()
        .await?;
    let counts = AttendanceCounts::by_event(&dates.iter().collect::<Vec<_>>()).await?;
    let events = dates
        .iter()
        .map(|event| {
            let counts = counts.get(&event.id).copied().filter(|_| can_see_attendees);
            UpcomingEvent {
                place: OsmPlace::of_meetup_date(event),
                id: event.id,
                url: visit.url(&format!("meetup/{}/event/{}", meetup.slug, event.id)),
                start: LocalMoment::of(event.start),
                description: event.description.clone(),
                recurrence_group: event.recurrence_group.map(|group| group.to_string()),
                attendees: counts.map(|counts| counts.attendees),
                might_attendees: counts.map(|counts| counts.might_attendees),
                nostr_attendees: counts.map(|counts| counts.nostr_attendees),
                nostr_might_attendees: counts.map(|counts| counts.nostr_might_attendees),
                edit_url: lead_by_me.then(|| visit.url(&format!("meetup/{}/events/{}/edit", meetup.id, event.id))),
                // `deleteEvent` deleted only for `leadByMe`, through the edit form's destroy route here.
                delete_url: lead_by_me.then(|| visit.url(&format!("meetup/{}/events/{}", meetup.id, event.id))),
            }
        })
        .collect();

    let seo = Seo::new(&visit, seo::MEETUPS_LANDINGPAGE)
        .await?
        .about(&meetup.name, meetup.intro.as_deref())
        .with_external_image(meetup.logo_url().await?);
    let place = meetup_parts::Place::of(&meetup);
    let landing = LandingMeetup {
        links: MeetupLinks::of(&meetup),
        id: meetup.id,
        name: meetup.name.clone(),
        slug: meetup.slug.clone(),
        logo: pages::thumb(&meetup.logo).await?,
        city: place.city,
        country: place.country,
        intro_html: markdown::optional(meetup.intro.as_deref()),
        community: meetup.community.clone(),
        latitude: Some(meetup.city.latitude),
        longitude: Some(meetup.city.longitude),
        nostr_address: address::state(
            meetup.nostr_coordinate.as_deref(),
            meetup.nostr_publishing_enabled,
            nostr.relays(),
        ),
    };

    Ok(inertia::render(
        "Meetups/Landingpage",
        MeetupsLandingpage {
            seo,
            events,
            lead_by_me,
            edit_url: (lead_by_me || may_update).then(|| visit.url(&format!("meetup-edit/{}", meetup.id))),
            create_event_url: lead_by_me.then(|| visit.url(&format!("meetup/{}/events/create", meetup.id))),
            nostr_publishing_notice: (lead_by_me || may_update) && meetup.nostr_publishing_enabled,
            calendar: calendar::stream(&visit, Some(meetup.id)).await?,
            meetup: landing,
        },
    ))
}
