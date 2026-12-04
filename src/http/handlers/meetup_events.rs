use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::tz::TimeZone;
use serde::Serialize;
use serde_json::{Value, json};

use crate::changes::Action;
use crate::http::pages::country_is;
use crate::http::requests::input;
use crate::http::requests::meetup_event::{self as requests, EventFields};
use crate::http::requests::meetup_event_list::{self, EventFilters};
use crate::http::resources::MeetupEventResource;
use crate::models::{AttendanceCounts, City, EventLink, Meetup, MeetupEvent, Tag, User, recurrence};
use crate::php;

/// Sets each column the request has on a create or an update builder.
macro_rules! set_fields {
    ($builder:expr, $fields:expr) => {{
        let fields: &EventFields = $fields;
        let mut builder = $builder;
        set_fields!(@each builder, fields, meetup_id, start, title, end, location, osm_type, osm_id, osm_name,
            osm_address, osm_lat, osm_lon, description, link, links, recurrence_type, recurrence_day_of_week,
            recurrence_day_position, recurrence_interval, recurrence_end_date);
        builder
    }};
    (@each $builder:ident, $fields:ident, $($column:ident),+) => {
        $(if let Some(value) = $fields.$column.clone() {
            $builder = $builder.$column(value);
        })+
    };
}
pub(crate) use set_fields;

#[laravel::query]
pub struct EventOptions {
    pub(super) locale: Option<Value>,
}

/// The meetup events the query filters select, by default those of the past seven days onwards,
/// shaped exactly as the PHP app's `MeetupEventController::index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    let filters = match meetup_event_list::validate(&request).await? {
        Ok(filters) => filters,
        Err(refusal) => return Ok(refusal),
    };
    let locale = requested_locale(filters.locale.as_ref(), request.header("accept-language"));

    Ok(Json(events(None, &filters, locale.as_deref()).await?).into_response())
}

/// The events starting within `range`, or all of them, narrowed by `filters` and with tag names
/// in `locale`. The default window of the filters applies only without a range.
pub async fn events(
    range: Option<(Timestamp, Timestamp)>,
    filters: &EventFilters,
    locale: Option<&str>,
) -> laravel::Result<Vec<EventItem>> {
    let app_locale = crate::localization::locale();
    let locale = locale.unwrap_or(&app_locale);
    let from = filters.from(range.is_none())?;
    let to = filters.to()?;

    // No ORDER BY, as in PHP.
    let events = MeetupEvent::query()
        .with((
            MeetupEvent::meetup.with((Meetup::city.with(City::country), Meetup::logo)),
            MeetupEvent::tags.query(|tags| tags.order_by(Tag::order_column)),
        ))
        .when_some(range, |query, (from, to)| {
            query.filter(MeetupEvent::start.ge(from) & MeetupEvent::start.le(to))
        })
        .when(!filters.meetup_ids.is_empty(), |query| {
            query.filter(MeetupEvent::meetup_id.is_in(filters.meetup_ids.iter().copied()))
        })
        .when_some(filters.country.as_deref(), |query, country| {
            query.filter(
                MeetupEvent::meetup
                    .exists_where(Meetup::city.exists_where(City::country.exists_where(country_is(country)))),
            )
        })
        // An event still running on `from` belongs to it: compared by its end, or by its start
        // when it has none.
        .when_some(from, |query, from| {
            query.filter(MeetupEvent::end.ge(from) | (MeetupEvent::end.is_null() & MeetupEvent::start.ge(from)))
        })
        .when_some(to, |query, to| query.filter(MeetupEvent::start.le(to)))
        .get()
        .await?;

    let counts = AttendanceCounts::by_event(&events.iter().collect::<Vec<_>>()).await?;
    let mut items = Vec::with_capacity(events.len());
    for event in &events {
        items.push(EventItem::new(event, counts.get(&event.id).copied().unwrap_or_default(), locale).await?);
    }

    Ok(items)
}

/// `TagResource::requestedLocale`: the `locale` query, else the language Symfony's
/// `getLanguages()` ranks first, up to its region.
pub(super) fn requested_locale(query: Option<&Value>, accept_language: Option<&str>) -> Option<String> {
    if let Some(Value::String(locale)) = query
        && !locale.is_empty()
    {
        return Some(locale.clone());
    }

    let mut languages: Vec<(f64, &str)> = accept_language?
        .split(',')
        .filter_map(|item| {
            let mut parts = item.split(';').map(str::trim);
            let value = parts.next().filter(|value| !value.is_empty())?;
            let quality = parts
                .find_map(|param| param.strip_prefix("q="))
                .and_then(|q| q.parse().ok())
                .unwrap_or(1.0);
            Some((quality, value))
        })
        .collect();
    languages.sort_by(|a, b| b.0.total_cmp(&a.0));
    let language = languages.first()?.1;

    // Symfony turns `en-US` into `en_US` (`i-klingon` into `klingon`); the controller keeps what
    // comes before `_`.
    Some(match language.split_once('-') {
        Some(("i", rest)) => rest.split('-').next().unwrap_or(rest).to_owned(),
        Some((primary, _)) => primary.to_lowercase(),
        None => language.split('_').next().unwrap_or(language).to_owned(),
    })
}

#[derive(Serialize)]
pub struct EventItem {
    id: i64,
    title: Option<String>,
    start: String,
    end: Option<String>,
    start_iso: String,
    end_iso: Option<String>,
    location: Option<String>,
    osm_type: Option<String>,
    osm_id: Option<i64>,
    osm_name: Option<String>,
    osm_address: Option<String>,
    osm_lat: Option<String>,
    osm_lon: Option<String>,
    description: Option<String>,
    link: Option<String>,
    links: Vec<EventLink>,
    tags: Vec<EventTag>,
    attendees: Option<usize>,
    might_attendees: Option<usize>,
    nostr_attendees: Option<usize>,
    nostr_might_attendees: Option<usize>,
    #[serde(rename = "meetup.name")]
    meetup_name: String,
    #[serde(rename = "meetup.portalLink")]
    meetup_portal_link: String,
    #[serde(rename = "meetup.url")]
    meetup_url: Option<String>,
    #[serde(rename = "meetup.country")]
    meetup_country: String,
    #[serde(rename = "meetup.city")]
    meetup_city: String,
    #[serde(rename = "meetup.longitude")]
    meetup_longitude: Value,
    #[serde(rename = "meetup.latitude")]
    meetup_latitude: Value,
    #[serde(rename = "meetup.twitter_username")]
    meetup_twitter_username: Option<String>,
    #[serde(rename = "meetup.website")]
    meetup_website: Option<String>,
    #[serde(rename = "meetup.simplex")]
    meetup_simplex: Option<String>,
    #[serde(rename = "meetup.signal")]
    meetup_signal: Option<String>,
    #[serde(rename = "meetup.nostr")]
    meetup_nostr: Option<String>,
    #[serde(rename = "meetup.logo")]
    meetup_logo: String,
    #[serde(rename = "meetup.rsvp_enabled")]
    meetup_rsvp_enabled: bool,
    nostr_address: Option<String>,
    meetup_id: i64,
    #[serde(rename = "meetup.id")]
    meetup_id_dotted: i64,
}

#[derive(Serialize)]
struct EventTag {
    name: String,
    locale: Option<String>,
}

impl EventItem {
    async fn new(event: &MeetupEvent, counts: AttendanceCounts, locale: &str) -> laravel::Result<Self> {
        let meetup = &*event.meetup;
        let city = &*meetup.city;
        let attendees_public = meetup.attendees_public;

        Ok(Self {
            id: event.id,
            title: event.title.clone(),
            start: php::date::minute(&event.start),
            end: event.end.as_ref().map(php::date::minute),
            start_iso: php::date::iso8601(&event.start),
            end_iso: event.end.as_ref().map(php::date::iso8601),
            location: event.location.clone(),
            osm_type: event.osm_type.clone(),
            osm_id: event.osm_id,
            osm_name: event.osm_name.clone(),
            osm_address: event.osm_address.clone(),
            // The `decimal:7` cast serializes a string with all seven places.
            osm_lat: event.osm_lat.as_ref().map(|lat| lat.with_scale(7).to_string()),
            osm_lon: event.osm_lon.as_ref().map(|lon| lon.with_scale(7).to_string()),
            description: event.description.clone(),
            link: event.link.clone(),
            links: event.link_list(),
            tags: event
                .tags
                .iter()
                .map(|tag| EventTag {
                    name: tag.display_name(locale).to_owned(),
                    locale: tag.display_locale(locale).map(str::to_owned),
                })
                .collect(),
            attendees: attendees_public.then_some(counts.attendees),
            might_attendees: attendees_public.then_some(counts.might_attendees),
            nostr_attendees: attendees_public.then_some(counts.nostr_attendees),
            nostr_might_attendees: attendees_public.then_some(counts.nostr_might_attendees),
            meetup_name: meetup.name.clone(),
            meetup_portal_link: crate::http::url::to(&format!("{}/meetup/{}", city.country.code, meetup.slug)),
            meetup_url: meetup.telegram_link.clone().or_else(|| meetup.webpage.clone()),
            meetup_country: city.country.code.to_uppercase(),
            meetup_city: city.name.clone(),
            meetup_longitude: php::json::float(city.longitude),
            meetup_latitude: php::json::float(city.latitude),
            meetup_twitter_username: meetup.twitter_username.clone(),
            meetup_website: meetup.webpage.clone(),
            meetup_simplex: meetup.simplex.clone(),
            meetup_signal: meetup.signal.clone(),
            meetup_nostr: meetup.nostr.clone(),
            meetup_logo: meetup.logo_url().await?,
            meetup_rsvp_enabled: meetup.rsvp_enabled,
            nostr_address: crate::nostr::address::time_based_event_coordinate(event.nostr_coordinate.as_deref()),
            meetup_id: event.meetup_id,
            meetup_id_dotted: event.meetup_id,
        })
    }
}

/// `MeetupEventController::store`: one event, or with a recurrence type and end date the whole
/// series, each recorded as created before the meetup's activity is recalculated once.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Query(options): Query<EventOptions>,
    request: Request,
) -> laravel::Result<Response> {
    let input = input(&request);
    requests::authorize_store(&user, &input).await?;
    let fields = requests::validate(&input, false).await?;
    let locale = requested_locale(options.locale.as_ref(), request.header("accept-language"));

    let series = fields.recurrence_type.flatten().is_some() && fields.recurrence_end_date.flatten().is_some();
    let body = if series {
        let events = create_series(&fields, user.id, locale.as_deref()).await?;
        json!({ "data": events.iter().map(MeetupEventResource::new).collect::<Vec<_>>() })
    } else {
        let event = set_fields!(MeetupEvent::create().created_by(Some(user.id)), &fields).await?;
        crate::changes::meetup_event(&event, Action::Created, Some(user.id), locale.as_deref()).await?;
        recalculate_meetup(event.meetup_id, Some(user.id)).await?;
        json!({ "data": fresh_with_tags(event.id, locale.as_deref()).await? })
    };

    Ok(Json(body).into_response().with_status(201))
}

/// `MeetupEventController::update`. An update that changes nothing records no change, but the
/// meetup's activity is recalculated all the same, as Eloquent's `saved` fires either way.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Query(options): Query<EventOptions>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let mut event = find_event(&id).await?;
    let input = input(&request);
    requests::authorize_update(&user, &event, &input).await?;
    let fields = requests::validate(&input, true).await?;
    let locale = requested_locale(options.locale.as_ref(), request.header("accept-language"));

    let before = event.updated_at;
    set_fields!(event.update(), &fields).await?;
    if event.updated_at != before {
        crate::changes::meetup_event(&event, Action::Updated, Some(user.id), locale.as_deref()).await?;
    }
    recalculate_meetup(event.meetup_id, Some(user.id)).await?;

    Ok(Json(
        json!({ "data": fresh_with_tags(event.id, locale.as_deref()).await? }),
    ))
}

/// Implicit binding of `{meetupEvent}` as the PHP app answers it: a key that isn't a number is a
/// Postgres error (500), a missing row Laravel's `ModelNotFoundException`.
pub(super) async fn find_event(id: &str) -> laravel::Result<MeetupEvent> {
    let Ok(key) = id.parse::<i64>() else {
        return Err(laravel::abort(500));
    };

    MeetupEvent::find(key)
        .await?
        .ok_or_else(|| crate::http::model_not_found("MeetupEvent", key))
}

/// `fresh()->load('tags')` as a resource.
pub(crate) async fn fresh_with_tags(id: i64, locale: Option<&str>) -> laravel::Result<MeetupEventResource> {
    let event = MeetupEvent::query()
        .with(MeetupEvent::tags.query(|tags| tags.order_by(Tag::order_column)))
        .filter(MeetupEvent::id.eq(id))
        .first()
        .await?
        .ok_or_else(|| crate::http::model_not_found("MeetupEvent", id))?;

    Ok(MeetupEventResource::with_tags(&event, locale))
}

/// `MeetupEventObserver::saved`: the event's meetup recalculates its activity.
pub(crate) async fn recalculate_meetup(meetup_id: i64, actor: Option<i64>) -> laravel::Result<()> {
    if let Some(mut meetup) = Meetup::find(meetup_id).await? {
        meetup.recalculate_activity(actor).await?;
    }

    Ok(())
}

/// `CreateMeetupEventSeries`: one event per occurrence, sharing the place, links and recurrence,
/// each as long as the first. The response lists them as they were created, without tags.
pub(crate) async fn create_series(
    fields: &EventFields,
    actor: i64,
    locale: Option<&str>,
) -> laravel::Result<Vec<MeetupEvent>> {
    let (Some(start), Some(Some(kind)), Some(Some(until))) =
        (fields.start, fields.recurrence_type, fields.recurrence_end_date)
    else {
        return Ok(Vec::new());
    };
    let utc = |timestamp: Timestamp| timestamp.to_zoned_datetime(TimeZone::UTC).datetime();
    let occurrences = recurrence::expand(
        utc(start),
        utc(until),
        kind,
        fields.recurrence_day_of_week.clone().flatten().as_deref(),
        fields.recurrence_day_position.clone().flatten().as_deref(),
        fields.recurrence_interval.flatten().map(i64::from),
    );
    let duration = fields.end.flatten().map(|end| end.as_second() - start.as_second());

    // The deprecated `link` is no column of its own here: a request with only `link` gets it as
    // the one entry of `links`, and `links`, an empty list included, wins as the model's mirror
    // lets it win.
    let links = match fields.links.clone().flatten() {
        Some(links) => Some(links),
        None => fields.link.clone().flatten().map(|link| json!([link])),
    };
    // Every copied column is written, `null` when the request left it out.
    let shared = EventFields {
        title: Some(fields.title.clone().flatten()),
        location: Some(fields.location.clone().flatten()),
        description: Some(fields.description.clone().flatten()),
        links: Some(links),
        osm_type: Some(fields.osm_type.clone().flatten()),
        osm_id: Some(fields.osm_id.flatten()),
        osm_name: Some(fields.osm_name.clone().flatten()),
        osm_address: Some(fields.osm_address.clone().flatten()),
        osm_lat: Some(fields.osm_lat.clone().flatten()),
        osm_lon: Some(fields.osm_lon.clone().flatten()),
        recurrence_type: Some(Some(kind)),
        recurrence_day_of_week: Some(fields.recurrence_day_of_week.clone().flatten()),
        recurrence_day_position: Some(fields.recurrence_day_position.clone().flatten()),
        recurrence_interval: Some(Some(fields.recurrence_interval.flatten().unwrap_or(1).max(1))),
        recurrence_end_date: Some(Some(until)),
        ..EventFields::default()
    };
    let group = laravel::str::uuid();
    let meetup_id = fields.meetup_id.unwrap_or_default();

    let mut events = Vec::with_capacity(occurrences.len());
    for occurrence in occurrences {
        let start = occurrence.to_zoned_datetime(TimeZone::UTC)?.timestamp();
        let end = duration
            .map(|seconds| Timestamp::from_second(start.as_second() + seconds))
            .transpose()?;
        let create = MeetupEvent::create()
            .meetup_id(meetup_id)
            .start(start)
            .end(end)
            .recurrence_group(Some(group))
            .attendees(Some(json!([])))
            .might_attendees(Some(json!([])))
            .created_by(Some(actor));
        let event = set_fields!(create, &shared).await?;
        crate::changes::meetup_event(&event, Action::Created, Some(actor), locale).await?;
        events.push(event);
    }
    recalculate_meetup(meetup_id, Some(actor)).await?;

    Ok(events)
}
