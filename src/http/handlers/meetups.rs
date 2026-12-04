use std::collections::{HashMap, HashSet};

use laravel::prelude::*;
use laravel::validation::Sometimes;
use serde::Serialize;
use serde_json::{Value, json};

use crate::changes::Action;
use crate::http::requests::meetup::{self as requests, MeetupFields, Rules, set_meetup_fields};
use crate::http::requests::{input, unauthorized};
use crate::http::resources::MeetupResource;
use crate::models::{AttendanceCounts, City, EventLink, Meetup, MeetupEvent, MeetupPolicy, User};
use crate::php;
use crate::verein;

/// The map's switches, which PHP's `$request->has()` turns on whenever they are sent, even as `0`.
#[laravel::query]
pub struct MapOptions {
    #[serde(rename = "withIntro")]
    with_intro: Sometimes<Option<Value>>,
    #[serde(rename = "withLogos")]
    with_logos: Sometimes<Option<Value>>,
}

/// The meetups on the community map, shaped exactly as the PHP app's `MeetupMapController`.
pub async fn index(Query(options): Query<MapOptions>) -> laravel::Result<Json<Vec<MapMeetup>>> {
    let with_intro = !options.with_intro.is_missing();
    let with_logos = !options.with_logos.is_missing();
    let gated: HashSet<i64> = verein::gated_meetup_ids().await?.into_iter().collect();

    // No ORDER BY, as in PHP: the map shows the rows in the order PostgreSQL returns them.
    let meetups = Meetup::query()
        .filter(Meetup::visible_on_map.eq(true))
        .with((
            Meetup::city.with(City::country),
            Meetup::meetup_events.query(|events| {
                events
                    .filter(MeetupEvent::start.ge(laravel::now()))
                    .order_by(MeetupEvent::start)
                    .order_by(MeetupEvent::id)
                    .limit(1)
            }),
        ))
        .when(with_logos, |query| query.with(Meetup::logo))
        .get()
        .await?;

    let next_events: Vec<&MeetupEvent> = meetups
        .iter()
        .filter_map(|meetup| meetup.meetup_events.first())
        .collect();
    let counts = AttendanceCounts::by_event(&next_events).await?;
    let mut map = Vec::with_capacity(meetups.len());

    for meetup in meetups {
        let logo = if with_logos {
            Some(match &*meetup.logo {
                Some(media) => media.url().await?,
                None => crate::http::url::to("img/domains/de-DE.jpg"),
            })
        } else {
            None
        };

        let has_room = gated.contains(&meetup.id);
        map.push(MapMeetup::new(meetup, has_room, with_intro, logo, &counts));
    }

    Ok(Json(map))
}

#[derive(Serialize)]
pub struct MapMeetup {
    id: i64,
    has_room: bool,
    name: String,
    #[serde(rename = "portalLink")]
    portal_link: String,
    url: Option<String>,
    top: Value,
    left: Value,
    country: String,
    state: Value,
    city: String,
    longitude: Value,
    latitude: Value,
    twitter_username: Option<String>,
    website: Option<String>,
    simplex: Option<String>,
    signal: Option<String>,
    nostr: Option<String>,
    rsvp_enabled: bool,
    attendees_public: bool,
    next_event: Option<NextEvent>,
    intro: Option<String>,
    logo: Option<String>,
}

#[derive(Serialize)]
pub struct NextEvent {
    id: i64,
    start: String,
    title: Option<String>,
    #[serde(rename = "portalLink")]
    portal_link: String,
    location: Option<String>,
    osm_name: Option<String>,
    osm_type: Option<String>,
    osm_id: Option<i64>,
    osm_address: Option<String>,
    description: Option<String>,
    link: Option<String>,
    links: Vec<EventLink>,
    attendees: Option<usize>,
    might_attendees: Option<usize>,
    nostr_attendees: Option<usize>,
    nostr_might_attendees: Option<usize>,
    nostr_note: String,
}

impl MapMeetup {
    fn new(
        meetup: Meetup,
        has_room: bool,
        with_intro: bool,
        logo: Option<String>,
        counts: &HashMap<i64, AttendanceCounts>,
    ) -> Self {
        let city = &*meetup.city;
        let country = &*city.country;
        let portal_link = crate::http::url::to(&format!("{}/meetup/{}", country.code, meetup.slug));
        let github = |key: &str| {
            meetup
                .github_data
                .as_ref()
                .and_then(|data| data.get(key))
                .map_or(Value::Null, php::json::round_trip)
        };
        let next_event = meetup.meetup_events.first().map(|event| {
            let counts = counts.get(&event.id).copied().unwrap_or_default();
            NextEvent::new(event, &portal_link, meetup.attendees_public.then_some(counts))
        });

        Self {
            id: meetup.id,
            has_room,
            portal_link,
            url: meetup.telegram_link.clone().or_else(|| meetup.webpage.clone()),
            top: github("top"),
            left: github("left"),
            country: country.code.to_uppercase(),
            state: github("state"),
            city: city.name.clone(),
            longitude: php::json::float(city.longitude),
            latitude: php::json::float(city.latitude),
            next_event,
            intro: if with_intro { meetup.intro.clone() } else { None },
            logo,
            name: meetup.name,
            twitter_username: meetup.twitter_username,
            website: meetup.webpage,
            simplex: meetup.simplex,
            signal: meetup.signal,
            nostr: meetup.nostr,
            rsvp_enabled: meetup.rsvp_enabled,
            attendees_public: meetup.attendees_public,
        }
    }
}

impl NextEvent {
    /// `counts` is none when the meetup keeps its attendees private.
    fn new(event: &MeetupEvent, meetup_link: &str, counts: Option<AttendanceCounts>) -> Self {
        let links = event.link_list();

        Self {
            id: event.id,
            // Carbon's JSON form; `start` is a timestamp(0) column, so the microseconds are always zero.
            start: event.start.format("%Y-%m-%dT%H:%M:%S.000000Z"),
            title: event.title.clone(),
            portal_link: format!("{meetup_link}/event/{}", event.id),
            location: event.location.clone(),
            osm_name: event.osm_name.clone(),
            osm_type: event.osm_type.clone(),
            osm_id: event.osm_id,
            osm_address: event.osm_address.clone(),
            description: event.description.clone(),
            link: links.first().map(|link| link.url.clone()),
            links,
            attendees: counts.map(|counts| counts.attendees),
            might_attendees: counts.map(|counts| counts.might_attendees),
            nostr_attendees: counts.map(|counts| counts.nostr_attendees),
            nostr_might_attendees: counts.map(|counts| counts.nostr_might_attendees),
            nostr_note: event.nostr_note().to_owned(),
        }
    }
}

/// `MeetupController::store`.
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    let input = input(&request);
    if !MeetupPolicy::create(&user) {
        return Err(unauthorized());
    }
    let fields = requests::validate(&input, Rules::ApiStore, None).await?;
    let meetup = create(&fields, &user).await?;

    Ok(Json(json!({ "data": fresh_resource(meetup.id).await? }))
        .into_response()
        .with_status(201))
}

/// `MeetupController::update`.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let mut meetup = find(&id).await?;
    let input = input(&request);
    if !MeetupPolicy::update(&user, &meetup).await? {
        return Err(unauthorized());
    }
    let fields = requests::validate(&input, Rules::ApiUpdate(meetup.id), None).await?;
    save(&mut meetup, &fields, &user).await?;

    Ok(Json(json!({ "data": fresh_resource(meetup.id).await? })))
}

/// `Meetup::create($validated)` as the user: the creator becomes a leader, and the change is recorded.
pub(crate) async fn create(fields: &MeetupFields, user: &User) -> laravel::Result<Meetup> {
    let meetup = set_meetup_fields!(Meetup::create().created_by(Some(user.id)), fields).await?;
    meetup.add_creator_as_leader().await?;
    crate::changes::meetup(&meetup, Action::Created, Some(user.id)).await?;

    Ok(meetup)
}

/// `$meetup->update($validated)`, recorded when anything changed.
pub(crate) async fn save(meetup: &mut Meetup, fields: &MeetupFields, user: &User) -> laravel::Result<()> {
    let before = meetup.updated_at;
    set_meetup_fields!(meetup.update(), fields).await?;
    if meetup.updated_at != before {
        crate::changes::meetup(meetup, Action::Updated, Some(user.id)).await?;
    }

    Ok(())
}

/// Implicit route binding by id, as the PHP app answers it: Postgres rejects a key that isn't a
/// number (500), and a missing row carries Laravel's `ModelNotFoundException` message.
pub(crate) async fn find(id: &str) -> laravel::Result<Meetup> {
    let Ok(key) = id.parse::<i64>() else {
        return Err(laravel::abort(500));
    };

    Meetup::find(key)
        .await?
        .ok_or_else(|| crate::http::model_not_found("Meetup", key))
}

/// `MeetupResource::make($meetup->fresh())`.
pub(crate) async fn fresh_resource(id: i64) -> laravel::Result<MeetupResource> {
    let meetup = Meetup::query()
        .with(Meetup::logo)
        .filter(Meetup::id.eq(id))
        .first()
        .await?
        .ok_or_else(|| crate::http::model_not_found("Meetup", id))?;

    MeetupResource::new(&meetup).await
}
