//! `dashboard`: the signed-in user's next dates and meetups, then the portal's top countries, top
//! meetups and newest activity (the PHP app's lazy `dashboard.*` components, rendered at once).
//! Adding and removing a meetup post to `dashboard_meetups`.

use std::collections::HashMap;

use laravel::db;
use laravel::inertia;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::{Date, date};
use serde::Serialize;

use crate::http::pages::{self, LocalMoment, Seo, Visit, seo};
use crate::http::redirect_page::RedirectPage;
use crate::models::{City, Country, Meetup, MeetupEvent, User};
use crate::php;

/// Rows in each top list, `->limit(15)`.
const TOP_LIMIT: i64 = 15;
/// Points of a sparkline, one per bucket of months.
const SPARKLINE_POINTS: usize = 12;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Dashboard {
    seo: Seo,
    upcoming_events: Vec<UpcomingEvent>,
    my_meetups: Vec<MyMeetup>,
    available_meetups: Vec<AvailableMeetup>,
    /// Where the picker posts `selectedMeetupId`, and below which a meetup's id removes it.
    meetups_url: String,
    top_countries: Vec<TopCountry>,
    top_meetups: Vec<TopMeetup>,
    activities: Vec<Activity>,
    /// The server's clock, so "vor 3 Tagen" reads the same in the server render and the browser.
    now: LocalMoment,
}

#[derive(Serialize)]
struct UpcomingEvent {
    id: i64,
    url: String,
    meetup_name: String,
    logo: Option<String>,
    flag: String,
    country_code: String,
    city: String,
    country: String,
    start: LocalMoment,
    title: Option<String>,
}

#[derive(Serialize)]
struct MyMeetup {
    id: i64,
    name: String,
    url: String,
    logo: Option<String>,
    is_active: bool,
    flag: String,
    country_code: String,
    city: String,
    is_leader: bool,
    /// The leader's links to the new-date and edit forms of the meetup.
    create_event_url: Option<String>,
    edit_url: Option<String>,
}

/// The picker's options: every meetup the user doesn't belong to, by name.
#[derive(Serialize)]
struct AvailableMeetup {
    id: i64,
    name: String,
    logo: Option<String>,
    city: String,
}

#[derive(Serialize)]
struct TopCountry {
    code: String,
    name: String,
    flag: String,
    url: String,
    user_count: i64,
    sparkline: Vec<i64>,
}

#[derive(Serialize)]
struct TopMeetup {
    id: i64,
    name: String,
    url: String,
    logo: Option<String>,
    is_active: bool,
    flag: String,
    country_code: String,
    users_count: i64,
    sparkline: Vec<i64>,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Activity {
    Meetup {
        id: i64,
        name: String,
        url: String,
        logo: Option<String>,
        is_active: bool,
        flag: String,
        country_code: String,
        city: String,
        country: String,
        created_at: Option<LocalMoment>,
    },
    Event {
        id: i64,
        meetup_name: String,
        url: String,
        logo: Option<String>,
        flag: String,
        country_code: String,
        start: LocalMoment,
        title: Option<String>,
        created_at: Option<LocalMoment>,
    },
}

/// `mount()`: a guest is sent to the login page, without remembering the dashboard.
pub async fn show(request: Request) -> laravel::Result<Response> {
    let visit = Visit::of(&request).await?;
    let Some(user) = &visit.user else {
        return Ok(RedirectPage::to(crate::http::url::to("login")).into_response());
    };

    let page = Dashboard {
        seo: Seo::new(&visit, seo::DASHBOARD).await?,
        upcoming_events: upcoming_events(user).await?,
        my_meetups: my_meetups(&visit, user).await?,
        available_meetups: available_meetups(user).await?,
        meetups_url: visit.url("dashboard/meetups"),
        top_countries: top_countries().await?,
        top_meetups: top_meetups().await?,
        activities: activities().await?,
        now: LocalMoment::of(laravel::now().timestamp()),
    };

    Ok(inertia::render("Dashboard", page).into_response())
}

fn flag(code: &str) -> String {
    crate::http::url::to(&format!("vendor/blade-flags/country-{}.svg", code.to_lowercase()))
}

/// `route('meetups.landingpage', ...)` under the meetup's own country.
pub(crate) fn landing_url(code: &str, slug: &str) -> String {
    crate::http::url::to(&format!(
        "{}/meetup/{}",
        php::route_parameter(code),
        php::route_parameter(slug)
    ))
}

/// The meetup with what every row shows: its city and country, and its logo.
fn meetups() -> db::Builder<Meetup> {
    Meetup::query().with((Meetup::city.with(City::country), Meetup::logo))
}

/// A date with its meetup's city, country and logo.
fn events() -> db::Builder<MeetupEvent> {
    MeetupEvent::query().with(MeetupEvent::meetup.with((Meetup::city.with(City::country), Meetup::logo)))
}

/// "Meine nächsten Meetup Termine": the next five dates of the user's meetups.
async fn upcoming_events(user: &User) -> laravel::Result<Vec<UpcomingEvent>> {
    let events = events()
        .has_where(MeetupEvent::meetup, Meetup::id.is_in(member_meetup_ids(user).await?))
        .filter(MeetupEvent::start.ge(laravel::now()))
        .order_by(MeetupEvent::start.asc())
        .limit(5)
        .get()
        .await?;

    let mut rows = Vec::with_capacity(events.len());
    for event in &events {
        let meetup = &*event.meetup;
        let country = &meetup.city.country;
        rows.push(UpcomingEvent {
            id: event.id,
            url: format!("{}/event/{}", landing_url(&country.code, &meetup.slug), event.id),
            meetup_name: meetup.name.clone(),
            logo: pages::thumb(&meetup.logo).await?,
            flag: flag(&country.code),
            country_code: country.code.to_lowercase(),
            city: meetup.city.name.clone(),
            country: country.name.clone(),
            start: LocalMoment::of(event.start),
            title: event.own_title().map(str::to_owned),
        });
    }

    Ok(rows)
}

async fn member_meetup_ids(user: &User) -> laravel::Result<Vec<i64>> {
    Meetup::query()
        .has_where(Meetup::users, User::id.eq(user.id))
        .pluck(Meetup::id)
        .await
}

/// "Meine Meetups": linked under the dashboard's country, with the leader's buttons.
async fn my_meetups(visit: &Visit, user: &User) -> laravel::Result<Vec<MyMeetup>> {
    let led = Meetup::query()
        .has_where(Meetup::leaders, User::id.eq(user.id))
        .pluck(Meetup::id)
        .await?;
    let meetups = meetups()
        .has_where(Meetup::users, User::id.eq(user.id))
        .order_by(Meetup::name.asc())
        .order_by(Meetup::id.asc())
        .get()
        .await?;

    let mut rows = Vec::with_capacity(meetups.len());
    for meetup in &meetups {
        let country = &meetup.city.country;
        let is_leader = led.contains(&meetup.id);
        rows.push(MyMeetup {
            id: meetup.id,
            name: meetup.name.clone(),
            url: visit.url(&format!("meetup/{}", php::route_parameter(&meetup.slug))),
            logo: pages::thumb(&meetup.logo).await?,
            is_active: meetup.is_active,
            flag: flag(&country.code),
            country_code: country.code.to_lowercase(),
            city: meetup.city.name.clone(),
            is_leader,
            create_event_url: is_leader.then(|| visit.url(&format!("meetup/{}/events/create", meetup.id))),
            edit_url: is_leader.then(|| visit.url(&format!("meetup-edit/{}", meetup.id))),
        });
    }

    Ok(rows)
}

async fn available_meetups(user: &User) -> laravel::Result<Vec<AvailableMeetup>> {
    let mine = member_meetup_ids(user).await?;
    let meetups = Meetup::query()
        .with((Meetup::city, Meetup::logo))
        .filter(Meetup::id.is_not_in(mine))
        .order_by(Meetup::name.asc())
        .get()
        .await?;

    let mut options = Vec::with_capacity(meetups.len());
    for meetup in &meetups {
        options.push(AvailableMeetup {
            id: meetup.id,
            name: meetup.name.clone(),
            logo: pages::thumb(&meetup.logo).await?,
            city: meetup.city.name.clone(),
        });
    }

    Ok(options)
}

#[derive(db::FromRow)]
struct CountryCount {
    id: i64,
    code: String,
    name: String,
    user_count: i64,
}

#[derive(db::FromRow)]
struct JoinedAt {
    owner: i64,
    created_at: Timestamp,
}

/// `dashboard.top-countries`: the fifteen countries with the most distinct meetup members.
async fn top_countries() -> laravel::Result<Vec<TopCountry>> {
    let countries = db::query!(
        "SELECT countries.id, countries.code, countries.name, COUNT(DISTINCT meetup_user.user_id) AS user_count
        FROM countries
        JOIN cities ON cities.country_id = countries.id
        JOIN meetups ON meetups.city_id = cities.id
        JOIN meetup_user ON meetup_user.meetup_id = meetups.id
        GROUP BY countries.id
        ORDER BY user_count DESC, countries.id
        LIMIT {TOP_LIMIT}"
    )
    .select_as::<CountryCount>()
    .await?;
    let ids: Vec<i64> = countries.iter().map(|country| country.id).collect();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let joined = db::query!(
        "SELECT DISTINCT cities.country_id AS owner, users.created_at
        FROM users
        JOIN meetup_user ON users.id = meetup_user.user_id
        JOIN meetups ON meetup_user.meetup_id = meetups.id
        JOIN cities ON meetups.city_id = cities.id
        WHERE cities.country_id IN ({...ids}) AND users.created_at IS NOT NULL
        ORDER BY users.created_at"
    )
    .select_as::<JoinedAt>()
    .await?;
    let mut sparklines = sparklines(joined);

    Ok(countries
        .into_iter()
        .map(|country| TopCountry {
            flag: flag(&country.code),
            url: crate::http::url::to(&format!("{}/map", php::route_parameter(&country.code))),
            sparkline: sparklines.remove(&country.id).unwrap_or_else(|| vec![0]),
            code: country.code,
            name: country.name,
            user_count: country.user_count,
        })
        .collect())
}

#[derive(db::FromRow)]
struct MeetupCount {
    id: i64,
    users_count: i64,
}

/// `dashboard.top-meetups`: the fifteen meetups with the most members.
async fn top_meetups() -> laravel::Result<Vec<TopMeetup>> {
    let counts = db::query!(
        "SELECT meetups.id, (SELECT COUNT(*) FROM meetup_user WHERE meetup_user.meetup_id = meetups.id) AS users_count
        FROM meetups
        ORDER BY users_count DESC, meetups.id
        LIMIT {TOP_LIMIT}"
    )
    .select_as::<MeetupCount>()
    .await?;
    let ids: Vec<i64> = counts.iter().map(|count| count.id).collect();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut loaded: HashMap<i64, Meetup> = meetups()
        .filter(Meetup::id.is_in(ids.clone()))
        .get()
        .await?
        .into_iter()
        .map(|meetup| (meetup.id, meetup))
        .collect();
    let joined = db::query!(
        "SELECT DISTINCT meetup_user.meetup_id AS owner, users.created_at
        FROM users
        JOIN meetup_user ON users.id = meetup_user.user_id
        WHERE meetup_user.meetup_id IN ({...ids}) AND users.created_at IS NOT NULL
        ORDER BY users.created_at"
    )
    .select_as::<JoinedAt>()
    .await?;
    let mut sparklines = sparklines(joined);

    let mut rows = Vec::with_capacity(counts.len());
    for count in counts {
        let Some(meetup) = loaded.remove(&count.id) else {
            continue;
        };
        let country = &meetup.city.country;
        rows.push(TopMeetup {
            id: meetup.id,
            url: landing_url(&country.code, &meetup.slug),
            logo: pages::thumb(&meetup.logo).await?,
            is_active: meetup.is_active,
            flag: flag(&country.code),
            country_code: country.code.to_lowercase(),
            users_count: count.users_count,
            sparkline: sparklines.remove(&meetup.id).unwrap_or_else(|| vec![0]),
            name: meetup.name,
        });
    }

    Ok(rows)
}

/// The distinct join dates of each owner, ascending, as sparklines.
fn sparklines(joined: Vec<JoinedAt>) -> HashMap<i64, Vec<i64>> {
    let mut dates: HashMap<i64, Vec<Timestamp>> = HashMap::new();
    for row in joined {
        dates.entry(row.owner).or_default().push(row.created_at);
    }
    let today = laravel::time::today();

    dates
        .into_iter()
        .map(|(owner, dates)| (owner, sparkline(&dates, today)))
        .collect()
}

/// Twelve cumulative counts, from the month of the first date to this month: the number of dates
/// up to the first of every `ceil(months / 12)`th month. Carbon 3's `diffInMonths` from that first
/// day to the end of this month is fractional, just under `months + 1`. Dates are UTC, as the PHP
/// app's default timezone; `dates` is sorted and not empty.
pub fn sparkline(dates: &[Timestamp], today: Date) -> Vec<i64> {
    let Some(first) = dates.first() else {
        return vec![0];
    };
    let Ok(first) = first.in_tz("UTC").map(|zoned| zoned.date()) else {
        return vec![0];
    };
    let month_index = |date: Date| i64::from(date.year()) * 12 + i64::from(date.month()) - 1;
    let months = month_index(today) - month_index(first) + 1;
    let interval = ((months + 11) / 12).max(1);

    let mut points = Vec::with_capacity(SPARKLINE_POINTS);
    let mut bucket = month_index(first);
    while points.len() < SPARKLINE_POINTS && bucket <= month_index(today) {
        let year = i16::try_from(bucket.div_euclid(12)).unwrap_or(i16::MAX);
        let month = i8::try_from(bucket.rem_euclid(12) + 1).unwrap_or(1);
        let cutoff = date(year, month, 1)
            .at(0, 0, 0, 0)
            .in_tz("UTC")
            .ok()
            .map(|day| day.timestamp());
        let count = cutoff.map_or(0, |cutoff| dates.iter().filter(|date| **date <= cutoff).count());
        points.push(i64::try_from(count).unwrap_or(i64::MAX));
        bucket += interval;
    }

    points
}

/// `dashboard.activities`: the five newest meetups and the five newest dates, newest first.
async fn activities() -> laravel::Result<Vec<Activity>> {
    let meetups = meetups().order_by(Meetup::created_at.desc()).limit(5).get().await?;
    let events = events().order_by(MeetupEvent::created_at.desc()).limit(5).get().await?;

    let mut entries: Vec<(Option<Timestamp>, Activity)> = Vec::with_capacity(10);
    for meetup in &meetups {
        let country: &Country = &meetup.city.country;
        entries.push((
            meetup.created_at,
            Activity::Meetup {
                id: meetup.id,
                name: meetup.name.clone(),
                url: landing_url(&country.code, &meetup.slug),
                logo: pages::thumb(&meetup.logo).await?,
                is_active: meetup.is_active,
                flag: flag(&country.code),
                country_code: country.code.to_lowercase(),
                city: meetup.city.name.clone(),
                country: country.name.clone(),
                created_at: meetup.created_at.map(LocalMoment::of),
            },
        ));
    }
    for event in &events {
        let meetup = &*event.meetup;
        let country = &meetup.city.country;
        entries.push((
            event.created_at,
            Activity::Event {
                id: event.id,
                meetup_name: meetup.name.clone(),
                url: format!("{}/event/{}", landing_url(&country.code, &meetup.slug), event.id),
                logo: pages::thumb(&meetup.logo).await?,
                flag: flag(&country.code),
                country_code: country.code.to_lowercase(),
                start: LocalMoment::of(event.start),
                title: event.own_title().map(str::to_owned),
                created_at: event.created_at.map(LocalMoment::of),
            },
        ));
    }
    // `sortByDesc` is stable and puts a missing date last.
    entries.sort_by(|(left, _), (right, _)| right.cmp(left));

    Ok(entries.into_iter().take(10).map(|(_, activity)| activity).collect())
}
