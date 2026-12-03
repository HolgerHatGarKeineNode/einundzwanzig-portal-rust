use serde::Serialize;

use super::TagResource;
use crate::models::CourseEvent;
use crate::php;

/// The PHP app's `CourseEventResource`.
#[derive(Serialize)]
pub struct CourseEventResource {
    id: i64,
    course_id: i64,
    city_id: Option<i64>,
    location: Option<String>,
    osm_type: Option<String>,
    osm_id: Option<i64>,
    osm_name: Option<String>,
    osm_address: Option<String>,
    osm_lat: Option<String>,
    osm_lon: Option<String>,
    from: String,
    to: String,
    from_iso: String,
    to_iso: String,
    link: String,
    /// `whenLoaded('tags')`: absent unless the caller loaded them.
    #[serde(skip_serializing_if = "Option::is_none")]
    tags: Option<Vec<TagResource>>,
    /// `whenLoaded('course')`: id and name.
    #[serde(skip_serializing_if = "Option::is_none")]
    course: Option<Neighbour>,
    /// `whenLoaded('city')`: id and name, `null` for an event without a city.
    #[serde(skip_serializing_if = "Option::is_none")]
    city: Option<Option<Neighbour>>,
    created_by: Option<i64>,
    created_at: Option<String>,
    created_at_iso: Option<String>,
    updated_at: Option<String>,
    updated_at_iso: Option<String>,
}

#[derive(Serialize)]
pub struct Neighbour {
    id: i64,
    name: String,
}

impl CourseEventResource {
    /// The event without its relations, as `fresh()` returns it.
    pub fn new(event: &CourseEvent) -> Self {
        Self {
            id: event.id,
            course_id: event.course_id,
            city_id: event.city_id,
            location: event.location.clone(),
            osm_type: event.osm_type.clone(),
            osm_id: event.osm_id,
            osm_name: event.osm_name.clone(),
            osm_address: event.osm_address.clone(),
            // The `decimal:7` cast serializes a string with all seven places.
            osm_lat: event.osm_lat.as_ref().map(|lat| lat.with_scale(7).to_string()),
            osm_lon: event.osm_lon.as_ref().map(|lon| lon.with_scale(7).to_string()),
            from: php::date::json(&event.from),
            to: php::date::json(&event.to),
            from_iso: php::date::iso8601(&event.from),
            to_iso: php::date::iso8601(&event.to),
            link: event.link.clone(),
            tags: None,
            course: None,
            city: None,
            created_by: event.created_by,
            created_at: event.created_at.as_ref().map(php::date::json),
            created_at_iso: event.created_at.as_ref().map(php::date::iso8601),
            updated_at: event.updated_at.as_ref().map(php::date::json),
            updated_at_iso: event.updated_at.as_ref().map(php::date::iso8601),
        }
    }

    /// The event with its loaded course and city, as the index lists it.
    pub fn with_neighbours(event: &CourseEvent) -> Self {
        Self {
            course: Some(Neighbour {
                id: event.course.id,
                name: event.course.name.clone(),
            }),
            city: Some(event.city.as_ref().map(|city| Neighbour {
                id: city.id,
                name: city.name.clone(),
            })),
            ..Self::new(event)
        }
    }

    /// The event with its loaded tags, course and city, as the change log records it.
    pub fn with_tags(event: &CourseEvent, locale: Option<&str>) -> Self {
        Self {
            tags: Some(event.tags.iter().map(|tag| TagResource::new(tag, locale)).collect()),
            ..Self::with_neighbours(event)
        }
    }
}
