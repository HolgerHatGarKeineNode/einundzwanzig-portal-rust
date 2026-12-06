//! The PHP app's `StoreCourseEventRequest` and `UpdateCourseEventRequest`.

use laravel::numeric::Decimal;
use laravel::time::Timestamp;
use laravel::time::tz::TimeZone;
use serde_json::{Map, Value};

use super::meetup_event::decimal;
use super::{END_OF_CALENDAR, unauthorized};
use crate::localization::trans;
use crate::models::{City, Course, CourseEvent, CourseEventPolicy, User};
use crate::php::validate::{self, Rule, Validator};

const OSM_TYPES: &[&str] = &["node", "way", "relation"];

/// The columns a write sets: each `Some` when the request has the field, holding its value.
#[derive(Clone, Default)]
pub struct CourseEventFields {
    pub course_id: Option<i64>,
    pub city_id: Option<i64>,
    pub location: Option<Option<String>>,
    pub osm_type: Option<Option<String>>,
    pub osm_id: Option<Option<i64>>,
    pub osm_name: Option<Option<String>>,
    pub osm_address: Option<Option<String>>,
    pub osm_lat: Option<Option<Decimal>>,
    pub osm_lon: Option<Option<Decimal>>,
    pub from: Option<Timestamp>,
    pub to: Option<Timestamp>,
    pub link: Option<String>,
}

/// Sets each column of `CourseEventFields` that the request has on a create or update builder.
macro_rules! set_course_event_fields {
    ($builder:expr, $fields:expr) => {{
        let fields: &$crate::http::requests::course_event::CourseEventFields = $fields;
        let mut builder = $builder;
        if let Some(course_id) = fields.course_id {
            builder = builder.course_id(course_id);
        }
        if let Some(city_id) = fields.city_id {
            builder = builder.city_id(Some(city_id));
        }
        if let Some(location) = fields.location.clone() {
            builder = builder.location(location);
        }
        if let Some(osm_type) = fields.osm_type.clone() {
            builder = builder.osm_type(osm_type);
        }
        if let Some(osm_id) = fields.osm_id {
            builder = builder.osm_id(osm_id);
        }
        if let Some(osm_name) = fields.osm_name.clone() {
            builder = builder.osm_name(osm_name);
        }
        if let Some(osm_address) = fields.osm_address.clone() {
            builder = builder.osm_address(osm_address);
        }
        if let Some(osm_lat) = fields.osm_lat.clone() {
            builder = builder.osm_lat(osm_lat);
        }
        if let Some(osm_lon) = fields.osm_lon.clone() {
            builder = builder.osm_lon(osm_lon);
        }
        if let Some(from) = fields.from {
            builder = builder.from(from);
        }
        if let Some(to) = fields.to {
            builder = builder.to(to);
        }
        if let Some(link) = fields.link.clone() {
            builder = builder.link(link);
        }
        builder
    }};
}
pub(crate) use set_course_event_fields;

/// `StoreCourseEventRequest::authorize`, narrowed to the course the event goes to. The PHP app
/// asks only `create`, which is always true, so any token could add dates to a foreign course;
/// the form has always asked `createForCourse`. A course that doesn't exist is left to `exists`.
pub async fn authorize_store(user: &User, input: &Map<String, Value>) -> laravel::Result<()> {
    if let Some(course) = target_course(input).await?
        && !CourseEventPolicy::create_for_course(user, &course).await?
    {
        return Err(unauthorized());
    }

    Ok(())
}

/// `UpdateCourseEventRequest::authorize`: the event, and, narrowed as on store, the course it
/// moves to.
pub async fn authorize_update(user: &User, event: &CourseEvent, input: &Map<String, Value>) -> laravel::Result<()> {
    if !CourseEventPolicy::update(user, event).await? {
        return Err(unauthorized());
    }
    let moves = validate::integer(input.get("course_id")).is_some_and(|id| id != event.course_id);
    if moves
        && let Some(course) = target_course(input).await?
        && !CourseEventPolicy::create_for_course(user, &course).await?
    {
        return Err(unauthorized());
    }

    Ok(())
}

async fn target_course(input: &Map<String, Value>) -> laravel::Result<Option<Course>> {
    match validate::integer(input.get("course_id")) {
        Some(id) => Course::find(id).await,
        None => Ok(None),
    }
}

/// The rules of both requests, in their order; `partial` adds the update's `sometimes`.
pub async fn validate(input: &Map<String, Value>, partial: bool) -> laravel::Result<CourseEventFields> {
    use Rule::*;

    let mut validator = Validator::new(input);
    let sometimes: &[Rule] = if partial { &[Sometimes] } else { &[] };
    let rules = |rules: &[Rule<'static>]| [sometimes, rules].concat();

    if validator.check("course_id", &rules(&[Required, Integer])).await?
        && let Some(id) = validate::integer(input.get("course_id"))
        && Course::find(id).await?.is_none()
    {
        validator.add("course_id", trans("Der angegebene Kurs existiert nicht.").await?);
    }
    if validator.check("city_id", &rules(&[Required, Integer])).await?
        && let Some(id) = validate::integer(input.get("city_id"))
        && City::find(id).await?.is_none()
    {
        validator.add("city_id", trans("Die angegebene Stadt existiert nicht.").await?);
    }
    validator
        .check("location", &rules(&[Nullable, String, Max(255)]))
        .await?;
    // The pair never gets `sometimes`: an absent half is exactly what `required_with` catches.
    validator
        .check("osm_type", &[Nullable, RequiredWith("osm_id"), In(OSM_TYPES)])
        .await?;
    validator
        .check("osm_id", &[Nullable, RequiredWith("osm_type"), Integer, Min(1)])
        .await?;
    validator
        .check("osm_name", &rules(&[Nullable, String, Max(255)]))
        .await?;
    validator
        .check("osm_address", &rules(&[Nullable, String, Max(255)]))
        .await?;
    validator
        .check("osm_lat", &rules(&[Nullable, Numeric, Between(-90, 90)]))
        .await?;
    validator
        .check("osm_lon", &rules(&[Nullable, Numeric, Between(-180, 180)]))
        .await?;
    validator
        .check("from", &rules(&[Required, Date, Before(END_OF_CALENDAR)]))
        .await?;
    validator
        .check(
            "to",
            &rules(&[Required, Date, AfterOrEqual("from"), Before(END_OF_CALENDAR)]),
        )
        .await?;
    validator.check("link", &rules(&[Required, Url, Max(2048)])).await?;
    validator.finish()?;

    let text = |key: &str| input.get(key).map(|value| value.as_str().map(str::to_owned));
    Ok(CourseEventFields {
        course_id: validate::integer(input.get("course_id")),
        city_id: validate::integer(input.get("city_id")),
        location: text("location"),
        osm_type: text("osm_type"),
        osm_id: input.get("osm_id").map(|value| validate::integer(Some(value))),
        osm_name: text("osm_name"),
        osm_address: text("osm_address"),
        osm_lat: input.get("osm_lat").map(decimal),
        osm_lon: input.get("osm_lon").map(decimal),
        from: timestamp(input.get("from")),
        to: timestamp(input.get("to")),
        link: input.get("link").and_then(Value::as_str).map(str::to_owned),
    })
}

/// A validated date as the `datetime` cast stores it: the wall-clock time, in UTC.
fn timestamp(value: Option<&Value>) -> Option<Timestamp> {
    let wall = validate::date(value)?;
    wall.to_zoned_datetime(TimeZone::UTC)
        .ok()
        .map(|zoned| zoned.timestamp())
}
