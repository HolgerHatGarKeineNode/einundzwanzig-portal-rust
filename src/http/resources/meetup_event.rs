use serde::Serialize;

use crate::models::{EventLink, MeetupEvent, RecurrenceType, Tag};
use crate::php;

/// The PHP app's `MeetupEventResource`.
#[derive(Serialize)]
pub struct MeetupEventResource {
    id: i64,
    meetup_id: i64,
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
    /// `whenLoaded('tags')`: absent unless the caller loaded them.
    #[serde(skip_serializing_if = "Option::is_none")]
    tags: Option<Vec<TagResource>>,
    recurrence_type: Option<RecurrenceType>,
    recurrence_day_of_week: Option<String>,
    recurrence_day_position: Option<String>,
    recurrence_interval: Option<i32>,
    recurrence_end_date: Option<String>,
    recurrence_end_date_iso: Option<String>,
    created_by: Option<i64>,
    created_at: Option<String>,
    created_at_iso: Option<String>,
    updated_at: Option<String>,
    updated_at_iso: Option<String>,
}

impl MeetupEventResource {
    /// The event without its tags, as a series response lists its occurrences.
    pub fn new(event: &MeetupEvent) -> Self {
        Self {
            id: event.id,
            meetup_id: event.meetup_id,
            title: event.title.clone(),
            start: php::date::json(&event.start),
            end: event.end.as_ref().map(php::date::json),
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
            tags: None,
            recurrence_type: event.recurrence_type,
            recurrence_day_of_week: event.recurrence_day_of_week.clone(),
            recurrence_day_position: event.recurrence_day_position.clone(),
            recurrence_interval: event.recurrence_interval,
            recurrence_end_date: event.recurrence_end_date.as_ref().map(php::date::json),
            recurrence_end_date_iso: event.recurrence_end_date.as_ref().map(php::date::iso8601),
            created_by: event.created_by,
            created_at: event.created_at.as_ref().map(php::date::json),
            created_at_iso: event.created_at.as_ref().map(php::date::iso8601),
            updated_at: event.updated_at.as_ref().map(php::date::json),
            updated_at_iso: event.updated_at.as_ref().map(php::date::iso8601),
        }
    }

    /// The event with its loaded tags named in `locale`, the client's requested locale.
    pub fn with_tags(event: &MeetupEvent, locale: Option<&str>) -> Self {
        let tags = event.tags.iter().map(|tag| TagResource::new(tag, locale)).collect();

        Self {
            tags: Some(tags),
            ..Self::new(event)
        }
    }
}

/// The PHP app's `TagResource`.
#[derive(Serialize)]
pub struct TagResource {
    id: i64,
    #[serde(rename = "type")]
    kind: Option<String>,
    name: String,
    locale: Option<String>,
    name_locale: Option<String>,
    slug: Option<String>,
    featured: bool,
    approved: bool,
    translations: serde_json::Value,
}

impl TagResource {
    pub fn new(tag: &Tag, requested: Option<&str>) -> Self {
        let app_locale = crate::localization::locale();
        let requested = requested.unwrap_or(&app_locale);
        let display = tag.display_locale(requested).map(str::to_owned);
        let slug_locale = display.clone().unwrap_or(app_locale.clone());

        Self {
            id: tag.id,
            kind: tag.kind.clone(),
            name: tag.display_name(requested).to_owned(),
            locale: display.clone(),
            name_locale: display,
            slug: tag.slug.get(&slug_locale).cloned(),
            featured: tag.featured,
            approved: tag.approved_at.is_some(),
            translations: serde_json::to_value(&*tag.name).unwrap_or_default(),
        }
    }
}
