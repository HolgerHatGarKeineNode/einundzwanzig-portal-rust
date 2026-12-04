//! The PHP app's `ListMeetupEventsRequest`: the query filters of `GET /api/meetup-events` and of
//! its dated variant.

use laravel::prelude::*;
use laravel::time::tz::TimeZone;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Map, Value, json};

use crate::http::middleware::JsonErrorResponse;
use crate::php;
use crate::php::validate::{Rule, Validator};

const KNOWN_PARAMETERS: [&str; 6] = ["locale", "meetup_id", "country", "from", "to", "upcoming"];

/// How far back the bare list reaches when neither `from` nor `to` narrows it.
const DEFAULT_PAST_DAYS: i64 = 7;

/// The validated filters of one request.
pub struct EventFilters {
    pub locale: Option<Value>,
    pub meetup_ids: Vec<i64>,
    pub country: Option<String>,
    from: Option<String>,
    to: Option<String>,
    upcoming: bool,
}

impl EventFilters {
    /// The start of the range: today with `upcoming`, the `from` day, or, when the default window
    /// applies and no `to` is given either, seven days back. Each at midnight UTC.
    pub fn from(&self, with_default_window: bool) -> laravel::Result<Option<Timestamp>> {
        let today = today();
        let day = if self.upcoming {
            Some(today)
        } else if let Some(from) = &self.from {
            Some(day(from)?)
        } else if with_default_window && self.to.is_none() {
            Some(today.checked_sub(DEFAULT_PAST_DAYS.days())?)
        } else {
            None
        };

        Ok(day.map(|day| utc(day.at(0, 0, 0, 0))))
    }

    /// The end of the range: the last microsecond of the `to` day in UTC.
    pub fn to(&self) -> laravel::Result<Option<Timestamp>> {
        self.to
            .as_deref()
            .map(|to| Ok(utc(day(to)?.at(23, 59, 59, 999_999_000))))
            .transpose()
    }
}

fn today() -> laravel::time::civil::Date {
    TimeZone::UTC.to_datetime(laravel::now().timestamp()).date()
}

/// The instant of a UTC wall-clock time. The last hours of the year 9999, which `date_format`
/// accepts and Carbon still holds, lie past the latest timestamp and become that timestamp, as no
/// event is that late.
pub fn utc(time: laravel::time::civil::DateTime) -> Timestamp {
    TimeZone::UTC.to_timestamp(time).unwrap_or(Timestamp::MAX)
}

/// A validated `Y-m-d`.
fn day(text: &str) -> laravel::Result<laravel::time::civil::Date> {
    Ok(text.parse()?)
}

/// Validates the query string, or answers with the PHP app's `422`, which is JSON whatever the
/// client accepts.
pub async fn validate(request: &Request) -> laravel::Result<Result<EventFilters, Response>> {
    let query = php::query::parse(request.uri().query().unwrap_or_default());
    let mut input = query.clone();
    prepare(&mut input);

    let mut validator = Validator::new(&input);
    validator.check("meetup_id", &meetup_id_rules(&input)).await?;
    let entries: Vec<String> = match input.get("meetup_id") {
        Some(Value::Array(ids)) => (0..ids.len()).map(|index| format!("meetup_id.{index}")).collect(),
        Some(Value::Object(ids)) => ids.keys().map(|key| format!("meetup_id.{key}")).collect(),
        _ => Vec::new(),
    };
    for entry in &entries {
        // Laravel names a field that a wildcard rule expanded to by its raw key.
        validator = validator.attribute(entry, entry.clone());
    }
    for entry in &entries {
        validator.check(entry, &[Rule::Integer, Rule::Min(1)]).await?;
    }
    validator
        .check("country", &[Rule::Sometimes, Rule::String, Rule::Size(2), Rule::Alpha])
        .await?;
    validator
        .check("from", &[Rule::Sometimes, Rule::DateFormat("Y-m-d")])
        .await?;
    validator
        .check(
            "to",
            &[Rule::Sometimes, Rule::DateFormat("Y-m-d"), Rule::AfterOrEqual("from")],
        )
        .await?;
    validator
        .check("upcoming", &[Rule::Sometimes, Rule::Boolean, Rule::Prohibits("from")])
        .await?;
    for unknown in query.keys().filter(|key| !KNOWN_PARAMETERS.contains(&key.as_str())) {
        validator.add(
            unknown.clone(),
            format!(
                "Unknown query parameter \"{unknown}\". Supported: {}.",
                KNOWN_PARAMETERS.join(", ")
            ),
        );
    }

    let messages = validator.messages();
    if let Some((_, first)) = messages.first() {
        let mut errors = Map::new();
        for (field, message) in &messages {
            let list = errors.entry(field.clone()).or_insert_with(|| json!([]));
            if let Value::Array(list) = list {
                list.push(Value::String(message.clone()));
            }
        }
        let mut response = Json(json!({ "message": first, "errors": errors }))
            .into_response()
            .with_status(422);
        response.extensions_mut().insert(JsonErrorResponse);
        return Ok(Err(response));
    }

    Ok(Ok(filters(input)))
}

/// `prepareForValidation`: a comma-separated `meetup_id` becomes a list, and `from=today` the
/// current day in UTC.
fn prepare(input: &mut Map<String, Value>) {
    if let Some(Value::String(ids)) = input.get("meetup_id") {
        let ids = ids
            .split(',')
            .map(php::trim)
            .filter(|id| !id.is_empty())
            .map(|id| Value::String(id.to_owned()))
            .collect();
        input.insert("meetup_id".to_owned(), Value::Array(ids));
    }
    if input.get("from").and_then(Value::as_str) == Some("today") {
        input.insert("from".to_owned(), Value::String(today().to_string()));
    }
}

/// `sometimes|array|min:1`. A PHP array with keys of its own, `meetup_id[a]=1`, is still an array.
fn meetup_id_rules(input: &Map<String, Value>) -> Vec<Rule<'static>> {
    if input.get("meetup_id").is_some_and(Value::is_object) {
        vec![Rule::Sometimes, Rule::Min(1)]
    } else {
        vec![Rule::Sometimes, Rule::Array, Rule::Min(1)]
    }
}

fn filters(mut input: Map<String, Value>) -> EventFilters {
    let ids: Vec<&Value> = match input.get("meetup_id") {
        Some(Value::Array(ids)) => ids.iter().collect(),
        Some(Value::Object(ids)) => ids.values().collect(),
        _ => Vec::new(),
    };
    let mut meetup_ids = Vec::new();
    for id in ids.into_iter().filter_map(Value::as_str).map(php::int_cast) {
        if !meetup_ids.contains(&id) {
            meetup_ids.push(id);
        }
    }
    let text = |input: &mut Map<String, Value>, key: &str| match input.remove(key) {
        Some(Value::String(text)) => Some(text),
        _ => None,
    };

    EventFilters {
        meetup_ids,
        country: text(&mut input, "country").map(|country| country.to_ascii_lowercase()),
        from: text(&mut input, "from"),
        to: text(&mut input, "to"),
        upcoming: input.get("upcoming").and_then(Value::as_str) == Some("1"),
        locale: input.remove("locale"),
    }
}
