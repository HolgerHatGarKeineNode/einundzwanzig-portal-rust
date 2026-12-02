use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::Value;

use crate::models::{City, EventLink, Meetup, MeetupEvent, Tag};
use crate::php;

#[laravel::query]
pub struct EventOptions {
    pub(super) locale: Option<Value>,
}

/// Every meetup event, shaped exactly as the PHP app's `MeetupEventController::index`.
pub async fn index(Query(options): Query<EventOptions>, request: Request) -> laravel::Result<Json<Vec<EventItem>>> {
    let locale = requested_locale(options.locale.as_ref(), request.header("accept-language"));

    Ok(Json(events(None, locale.as_deref()).await?))
}

/// The events starting within `range`, or all of them, with tag names in `locale`.
pub async fn events(range: Option<(Timestamp, Timestamp)>, locale: Option<&str>) -> laravel::Result<Vec<EventItem>> {
    let app_locale = crate::localization::locale();
    let locale = locale.unwrap_or(&app_locale);

    // No ORDER BY, as in PHP.
    let events = MeetupEvent::query()
        .with((
            MeetupEvent::meetup.with((Meetup::city.with(City::country), Meetup::logo)),
            MeetupEvent::tags.query(|tags| tags.order_by(Tag::order_column)),
        ))
        .when_some(range, |query, (from, to)| {
            query.filter(MeetupEvent::start.ge(from) & MeetupEvent::start.le(to))
        })
        .get()
        .await?;

    let mut items = Vec::with_capacity(events.len());
    for event in &events {
        items.push(EventItem::new(event, locale).await?);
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
}

#[derive(Serialize)]
struct EventTag {
    name: String,
    locale: Option<String>,
}

impl EventItem {
    async fn new(event: &MeetupEvent, locale: &str) -> laravel::Result<Self> {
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
            attendees: attendees_public.then(|| MeetupEvent::count_of(event.attendees.as_ref())),
            might_attendees: attendees_public.then(|| MeetupEvent::count_of(event.might_attendees.as_ref())),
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
        })
    }
}
