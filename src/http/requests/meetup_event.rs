//! The PHP app's `StoreMeetupEventRequest` and `UpdateMeetupEventRequest`.

use laravel::numeric::Decimal;
use laravel::time::Timestamp;
use laravel::time::tz::TimeZone;
use serde_json::{Map, Value};

use super::{END_OF_CALENDAR, unauthorized};
use crate::models::{Meetup, MeetupEvent, MeetupEventPolicy, MeetupPolicy, RecurrenceType, User};
use crate::php::validate::{self, Rule, Validator};

const RECURRENCE_TYPES: &[&str] = &["daily", "weekly", "monthly", "yearly", "custom"];
const OSM_TYPES: &[&str] = &["node", "way", "relation"];
/// Every 365th day, week or month at most. The PHP app had no bound, so a value past the integer
/// column failed with a 500, and a weekly series past about a million weeks overflows a date span.
const MAX_RECURRENCE_INTERVAL: i64 = 365;

/// The columns a write sets: each `Some` when the request has the field, holding its value.
#[derive(Clone, Default)]
pub struct EventFields {
    pub meetup_id: Option<i64>,
    pub start: Option<Timestamp>,
    pub title: Option<Option<String>>,
    pub end: Option<Option<Timestamp>>,
    pub location: Option<Option<String>>,
    pub osm_type: Option<Option<String>>,
    pub osm_id: Option<Option<i64>>,
    pub osm_name: Option<Option<String>>,
    pub osm_address: Option<Option<String>>,
    pub osm_lat: Option<Option<Decimal>>,
    pub osm_lon: Option<Option<Decimal>>,
    pub description: Option<Option<String>>,
    pub link: Option<Option<String>>,
    pub links: Option<Option<Value>>,
    pub recurrence_type: Option<Option<RecurrenceType>>,
    pub recurrence_day_of_week: Option<Option<String>>,
    pub recurrence_day_position: Option<Option<String>>,
    pub recurrence_interval: Option<Option<i32>>,
    pub recurrence_end_date: Option<Option<Timestamp>>,
}

/// `StoreMeetupEventRequest::authorize`: a meetup that doesn't exist is left to the `exists` rule.
pub async fn authorize_store(user: &User, input: &Map<String, Value>) -> laravel::Result<()> {
    let target = target_meetup(input).await?;
    if let Some(meetup) = target
        && !MeetupPolicy::update(user, &meetup).await?
    {
        return Err(unauthorized());
    }

    Ok(())
}

/// `UpdateMeetupEventRequest::authorize`: the event, and the meetup it moves to.
pub async fn authorize_update(user: &User, event: &MeetupEvent, input: &Map<String, Value>) -> laravel::Result<()> {
    if !MeetupEventPolicy::update(user, event).await? {
        return Err(unauthorized());
    }
    let filled = input.get("meetup_id").is_some_and(|value| !value.is_null());
    if filled
        && let Some(meetup) = target_meetup(input).await?
        && !MeetupPolicy::update(user, &meetup).await?
    {
        return Err(unauthorized());
    }

    Ok(())
}

/// `Meetup::find($this->input('meetup_id'))`. Postgres rejects a key that isn't a whole number,
/// which the PHP app answers with a `500`; here such a key finds nothing and fails validation.
async fn target_meetup(input: &Map<String, Value>) -> laravel::Result<Option<Meetup>> {
    match validate::integer(input.get("meetup_id")) {
        Some(id) => Meetup::find(id).await,
        None => Ok(None),
    }
}

/// The rules of both requests, in their order; `partial` adds the update's `sometimes`.
pub async fn validate(input: &Map<String, Value>, partial: bool) -> laravel::Result<EventFields> {
    use Rule::*;

    let mut validator = Validator::new(input);
    let sometimes: &[Rule] = if partial { &[Sometimes] } else { &[] };
    let rules = |rules: &[Rule<'static>]| [sometimes, rules].concat();

    if validator.check("meetup_id", &rules(&[Required, Integer])).await?
        && let Some(id) = validate::integer(input.get("meetup_id"))
        && Meetup::find(id).await?.is_none()
    {
        let message = crate::localization::trans("Das angegebene Meetup existiert nicht.").await?;
        validator.add("meetup_id", message);
    }
    validator
        .check("start", &rules(&[Required, Date, Before(END_OF_CALENDAR)]))
        .await?;
    validator.check("title", &rules(&[Nullable, String, Max(255)])).await?;
    validator
        .check(
            "end",
            &rules(&[Nullable, Date, After("start"), Before(END_OF_CALENDAR)]),
        )
        .await?;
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
    validator.check("description", &rules(&[Nullable, String])).await?;
    validator.check("link", &rules(&[Nullable, Url, Max(2048)])).await?;
    validator
        .check("links", &rules(&[Nullable, Array, Max(MeetupEvent::MAX_LINKS)]))
        .await?;
    // Laravel expands `links.*.url` and then `links.*.label` over every entry the body has.
    let entries = link_entries(input.get("links"));
    for entry in &entries {
        validator
            .check(&format!("links.{entry}.url"), &[Required, Url, Max(2048)])
            .await?;
    }
    for entry in &entries {
        validator
            .check(&format!("links.{entry}.label"), &[Nullable, String, Max(100)])
            .await?;
    }
    validator
        .check("recurrence_type", &rules(&[Nullable, In(RECURRENCE_TYPES)]))
        .await?;
    validator
        .check("recurrence_day_of_week", &rules(&[Nullable, String, Max(255)]))
        .await?;
    validator
        .check("recurrence_day_position", &rules(&[Nullable, String, Max(255)]))
        .await?;
    validator
        .check(
            "recurrence_interval",
            &rules(&[Nullable, Integer, Min(1), Max(MAX_RECURRENCE_INTERVAL)]),
        )
        .await?;
    validator
        .check(
            "recurrence_end_date",
            &rules(&[Nullable, Date, AfterOrEqual("start"), Before(END_OF_CALENDAR)]),
        )
        .await?;
    validator.finish()?;

    fields(input)
}

/// The keys of the `links` entries a wildcard rule expands over.
fn link_entries(links: Option<&Value>) -> Vec<String> {
    match links {
        Some(Value::Array(list)) => (0..list.len()).map(|index| index.to_string()).collect(),
        Some(Value::Object(map)) => map.keys().cloned().collect(),
        _ => Vec::new(),
    }
}

/// The validated fields as column values.
fn fields(input: &Map<String, Value>) -> laravel::Result<EventFields> {
    let text = |key: &str| input.get(key).map(|value| value.as_str().map(str::to_owned));
    let date = |key: &str| input.get(key).map(|value| timestamp(Some(value)));

    Ok(EventFields {
        meetup_id: validate::integer(input.get("meetup_id")),
        start: timestamp(input.get("start")),
        title: text("title"),
        end: date("end"),
        location: text("location"),
        osm_type: text("osm_type"),
        osm_id: input.get("osm_id").map(|value| validate::integer(Some(value))),
        osm_name: text("osm_name"),
        osm_address: text("osm_address"),
        osm_lat: input.get("osm_lat").map(decimal),
        osm_lon: input.get("osm_lon").map(decimal),
        description: text("description"),
        link: text("link"),
        links: input
            .get("links")
            .map(|value| (!value.is_null()).then(|| value.clone())),
        recurrence_type: input
            .get("recurrence_type")
            .map(|value| serde_json::from_value(value.clone()).ok()),
        recurrence_day_of_week: text("recurrence_day_of_week"),
        recurrence_day_position: text("recurrence_day_position"),
        recurrence_interval: match input.get("recurrence_interval") {
            None => None,
            Some(value) => Some(
                validate::integer(Some(value))
                    .map(i32::try_from)
                    .transpose()
                    .map_err(|_| laravel::abort(500))?,
            ),
        },
        recurrence_end_date: date("recurrence_end_date"),
    })
}

/// A validated date as the `datetime` cast stores it: the wall-clock time, in UTC.
fn timestamp(value: Option<&Value>) -> Option<Timestamp> {
    let wall = validate::date(value)?;
    wall.to_zoned_datetime(TimeZone::UTC)
        .ok()
        .map(|zoned| zoned.timestamp())
}

/// A validated number as Postgres reads the bound text.
pub(crate) fn decimal(value: &Value) -> Option<Decimal> {
    match value {
        Value::Number(number) => number.to_string().parse().ok(),
        Value::String(text) => text.parse().ok(),
        _ => None,
    }
}
