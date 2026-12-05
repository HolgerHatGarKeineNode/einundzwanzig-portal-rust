//! `meetups.index`, `meetups.index-all` and `meetups.index-region`: the meetup list.

use std::collections::HashMap;

use laravel::db;
use laravel::inertia::{self, Page};
use laravel::pagination::Paginator;
use laravel::prelude::*;
use serde::Serialize;

use super::meetup_parts::{self, MeetupLinks};
use crate::http::pages::calendar::{self, CalendarStream};
use crate::http::pages::choosers::{self, RegionChooser};
use crate::http::pages::{self, ListQuery, LocalMoment, Seo, Visit, country_is, seo};
use crate::models::{AttendanceCounts, City, Meetup, MeetupEvent, MeetupPolicy};

const PER_PAGE: u64 = 15;

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Scope {
    Country,
    All,
    Region,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MeetupsIndex {
    seo: Seo,
    scope: Scope,
    meetups: Paginator<MeetupRow>,
    search: String,
    region_name: Option<String>,
    region_chooser: Option<RegionChooser>,
    calendar: CalendarStream,
    create_url: Option<String>,
    country_url: String,
}

#[derive(Serialize)]
struct MeetupRow {
    #[serde(flatten)]
    links: MeetupLinks,
    id: i64,
    name: String,
    /// The link text; the aria-label and the title keep `name`.
    short_name: String,
    slug: String,
    url: String,
    logo: Option<String>,
    is_active: bool,
    city: Option<String>,
    country: Option<String>,
    region: Option<String>,
    last_event_at: Option<LocalMoment>,
    next_event: Option<NextEvent>,
    edit_url: Option<String>,
    create_event_url: Option<String>,
}

#[derive(Serialize)]
struct NextEvent {
    id: i64,
    url: String,
    start: LocalMoment,
    /// The event's own title; the card names the meetup already.
    title: Option<String>,
    attendees: usize,
    might_attendees: usize,
}

pub async fn index(Query(query): Query<ListQuery>, request: Request) -> laravel::Result<Page> {
    list(query, request, Scope::Country).await
}

pub async fn index_all(Query(query): Query<ListQuery>, request: Request) -> laravel::Result<Page> {
    list(query, request, Scope::All).await
}

pub async fn index_region(Query(query): Query<ListQuery>, request: Request) -> laravel::Result<Page> {
    list(query, request, Scope::Region).await
}

async fn list(query: ListQuery, request: Request, scope: Scope) -> laravel::Result<Page> {
    let visit = Visit::of(&request).await?;
    let region = visit.region().await?;
    let search = query.search();

    let mut meetups = Meetup::query().with((
        Meetup::city.with((City::country, City::region)),
        Meetup::logo,
        Meetup::leaders,
        Meetup::meetup_events.query(meetup_parts::upcoming),
    ));
    if !matches!(scope, Scope::All) {
        meetups = meetups.has_where(Meetup::city, City::country.exists_where(country_is(&visit.country)));
    }
    if let Some(region) = &region {
        meetups = meetups.has_where(Meetup::city, City::region_id.eq(region.id));
    }
    if let Some(pattern) = pages::like_pattern(&search) {
        meetups = meetups.filter(Meetup::name.like(pattern));
    }
    // Dates ahead first, by the next one; Postgres sorts the meetups without one last, as the
    // PHP query's `has_future_events desc, next_event_start asc nulls last` did.
    let next_date = db::table("meetup_events")
        .select([MeetupEvent::start.min()])
        .filter(MeetupEvent::meetup_id.expr().eq(Meetup::id.expr()))
        .filter(MeetupEvent::start.ge(laravel::now()));
    let page = meetups
        .order_by(next_date.asc())
        .order_by(Meetup::id.asc())
        .paginate(PER_PAGE)
        .await?
        .with_query_string();
    let counts = meetup_parts::next_event_counts(page.items()).await?;
    let mut rows = Vec::with_capacity(page.items().len());
    for meetup in page.items() {
        rows.push(row(&visit, &request, meetup, &counts).await?);
    }
    let meetups = pages::with_rows(page, rows);

    Ok(inertia::render(
        "Meetups/Index",
        MeetupsIndex {
            seo: Seo::new(&visit, seo::MEETUPS_INDEX).await?,
            scope,
            meetups,
            search,
            region_name: region.map(|region| region.name),
            region_chooser: choosers::region_chooser(&visit, "meetups").await?,
            calendar: calendar::stream(&visit, None).await?,
            create_url: visit.signed_in_url("meetup-create"),
            country_url: crate::http::url::to(&format!("{}/meetups", crate::php::route_parameter(&visit.country))),
        },
    ))
}

async fn row(
    visit: &Visit,
    request: &Request,
    meetup: &Meetup,
    counts: &HashMap<i64, AttendanceCounts>,
) -> laravel::Result<MeetupRow> {
    let lead_by_me = match &visit.user {
        Some(user) => meetup.is_leader(user).await?,
        None => false,
    };
    let may_update = request.can(MeetupPolicy::update, meetup).await?;
    let place = meetup_parts::Place::of(meetup);
    let url = visit.url(&format!("meetup/{}", meetup.slug));
    let next_event = meetup_parts::next_event(meetup).map(|event| {
        let counts = meetup_parts::shown_counts(meetup, event, counts);
        NextEvent {
            id: event.id,
            url: format!("{url}/event/{}", event.id),
            start: LocalMoment::of(event.start),
            title: event.own_title().map(str::to_owned),
            attendees: counts.attendees,
            might_attendees: counts.might_attendees,
        }
    });

    Ok(MeetupRow {
        links: MeetupLinks::of(meetup),
        id: meetup.id,
        name: meetup.name.clone(),
        short_name: meetup.short_name().to_owned(),
        slug: meetup.slug.clone(),
        url,
        logo: pages::thumb(&meetup.logo).await?,
        is_active: meetup.is_active,
        city: place.city,
        country: place.country,
        region: place.region,
        last_event_at: meetup.last_event_at.map(LocalMoment::of),
        next_event,
        edit_url: (lead_by_me || may_update).then(|| visit.url(&format!("meetup-edit/{}", meetup.id))),
        create_event_url: lead_by_me.then(|| visit.url(&format!("meetup/{}/events/create", meetup.id))),
    })
}
