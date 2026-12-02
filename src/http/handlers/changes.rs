use hmac::{Hmac, KeyInit, Mac};
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use laravel::validation::{InvalidInput, Sometimes};
use serde::Serialize;
use serde_json::Value;
use sha2::Sha256;

use crate::models::ApiChange;
use crate::php;

const DEFAULT_LIMIT: u64 = 100;
const MAX_LIMIT: u64 = 1000;
/// The change log's resource names, in the order the docs list them.
pub const RESOURCES: [&str; 6] = ["meetup", "meetup-event", "city", "course", "course-event", "lecturer"];

#[laravel::query]
pub struct ChangeFilters {
    since: Sometimes<Option<Value>>,
    resource: Sometimes<Option<Value>>,
    limit: Sometimes<Option<Value>>,
}

/// Where a client resumes reading the change log.
enum Cursor {
    Sequence(i64),
    Timestamp(Timestamp),
}

/// The PHP app's `ChangeController::index`: the change log after a cursor, oldest first, or its
/// latest entries without one.
pub async fn index(Query(filters): Query<ChangeFilters>, request: Request) -> laravel::Result<Json<ChangePage>> {
    let since = scalar(filters.since.present());
    let resources = resource_filter(filters.resource.present());
    let limit = scalar(filters.limit.present());

    let mut errors = InvalidInput::new();
    let cursor = match since.as_ref() {
        None => None,
        Some(Value::String(since)) => match cursor(since) {
            Ok(cursor) => Some(cursor),
            Err(message) => {
                errors.add("since", message);
                None
            }
        },
        Some(_) => {
            errors.add("since", "The since field must be a string.");
            None
        }
    };
    match &resources {
        Ok(resources) => {
            for (index, resource) in resources.iter().enumerate() {
                if !RESOURCES.contains(&resource.as_str()) {
                    errors.add(
                        format!("resource.{index}"),
                        format!("The selected resource.{index} is invalid."),
                    );
                }
            }
        }
        Err(message) => {
            errors.add("resource", *message);
        }
    }
    let limit = match limit.as_ref().map(validate_limit) {
        None => DEFAULT_LIMIT,
        Some(Ok(limit)) => limit,
        Some(Err(message)) => {
            errors.add("limit", message);
            DEFAULT_LIMIT
        }
    };
    if !errors.is_empty() {
        return Err(errors.into());
    }
    let resources = resources.unwrap_or_default();

    let query = ApiChange::query().when(!resources.is_empty(), |query| {
        query.filter(ApiChange::resource.is_in(resources.clone()))
    });
    let (rows, has_more) = match &cursor {
        Some(cursor) => {
            let query = match cursor {
                Cursor::Sequence(sequence) => query.filter(ApiChange::id.gt(*sequence)),
                Cursor::Timestamp(timestamp) => query.filter(ApiChange::occurred_at.gt(*timestamp)),
            };
            let mut rows = query.order_by(ApiChange::id).limit(limit + 1).get().await?;
            let has_more = rows.len() as u64 > limit;
            rows.truncate(limit as usize);
            (rows, has_more)
        }
        None => {
            let mut rows = query.order_by(ApiChange::id.desc()).limit(limit).get().await?;
            rows.reverse();
            (rows, false)
        }
    };

    count_request(&request, since.as_ref(), &resources, limit, rows.len());

    let sequence = match cursor {
        Some(Cursor::Sequence(sequence)) => Some(sequence),
        _ => None,
    };

    Ok(Json(ChangePage {
        next_since: rows.last().map(|row| row.id).or(sequence),
        changes: rows.iter().map(|row| php::json::array_cast(&row.payload)).collect(),
        has_more,
        cursor_expired: cursor_expired(cursor.as_ref()).await?,
    }))
}

#[derive(Serialize)]
pub struct ChangePage {
    changes: Vec<Value>,
    next_since: Option<i64>,
    has_more: bool,
    cursor_expired: bool,
}

/// A query value as `$request->input()` reads it, with a blank string as `null`.
fn scalar(value: Option<&Option<Value>>) -> Option<Value> {
    match value.cloned().flatten() {
        Some(Value::String(text)) if text.is_empty() => None,
        other => other,
    }
}

/// `prepareForValidation` splits a comma-separated `resource`; `resourceFilter` drops repeats.
fn resource_filter(value: Option<&Option<Value>>) -> Result<Vec<String>, &'static str> {
    let resources: Vec<String> = match value {
        None => Vec::new(),
        Some(Some(Value::String(list))) => list
            .split(',')
            .map(php::trim)
            .filter(|resource| !resource.is_empty())
            .map(str::to_owned)
            .collect(),
        Some(Some(Value::Array(list))) => list
            .iter()
            .map(|item| item.as_str().unwrap_or_default().to_owned())
            .collect(),
        Some(Some(Value::Object(map))) => map
            .values()
            .map(|item| item.as_str().unwrap_or_default().to_owned())
            .collect(),
        Some(_) => return Err("The resource field must be an array."),
    };

    let mut unique: Vec<String> = Vec::with_capacity(resources.len());
    for resource in resources {
        if !unique.contains(&resource) {
            unique.push(resource);
        }
    }

    Ok(unique)
}

/// `IndexChangeRequest::cursorRule`: a non-negative whole sequence number, or a date.
fn cursor(since: &str) -> Result<Cursor, &'static str> {
    if let Some(number) = php::numeric(since) {
        return if number < 0.0 || number.fract() != 0.0 {
            Err("The since cursor must be a non-negative sequence number.")
        } else {
            Ok(Cursor::Sequence(php::int(since).unwrap_or_default()))
        };
    }

    parse_timestamp(since)
        .map(Cursor::Timestamp)
        .ok_or("The since cursor must be a sequence number or an ISO-8601 timestamp.")
}

/// ISO 8601 as `CarbonImmutable::parse` reads it; a time without an offset is UTC.
fn parse_timestamp(since: &str) -> Option<Timestamp> {
    let utc = laravel::time::tz::TimeZone::UTC;

    since
        .parse::<Timestamp>()
        .ok()
        .or_else(|| {
            since
                .parse::<civil::DateTime>()
                .ok()
                .and_then(|datetime| utc.to_timestamp(datetime).ok())
        })
        .or_else(|| {
            since
                .parse::<civil::Date>()
                .ok()
                .and_then(|date| utc.to_timestamp(date.at(0, 0, 0, 0)).ok())
        })
}

/// `nullable|integer|min:1|max:1000`.
fn validate_limit(limit: &Value) -> Result<u64, &'static str> {
    let integer = match limit {
        Value::String(text) => php::trim(text)
            .parse::<i64>()
            .ok()
            .filter(|_| !has_leading_zero(php::trim(text))),
        _ => None,
    };

    match integer {
        None => Err("The limit field must be an integer."),
        Some(limit) if limit < 1 => Err("The limit field must be at least 1."),
        Some(limit) => u64::try_from(limit)
            .ok()
            .filter(|limit| *limit <= MAX_LIMIT)
            .ok_or("The limit field must not be greater than 1000."),
    }
}

/// `FILTER_VALIDATE_INT` rejects `07`, which it would read as octal.
fn has_leading_zero(text: &str) -> bool {
    let digits = text.trim_start_matches(['+', '-']);
    digits.len() > 1 && digits.starts_with('0')
}

async fn cursor_expired(cursor: Option<&Cursor>) -> laravel::Result<bool> {
    Ok(match cursor {
        Some(Cursor::Sequence(sequence)) => ApiChange::query()
            .min(ApiChange::id)
            .await?
            .is_some_and(|oldest: i64| *sequence < oldest),
        Some(Cursor::Timestamp(timestamp)) => ApiChange::query()
            .min(ApiChange::occurred_at)
            .await?
            .is_some_and(|oldest: Timestamp| *timestamp < oldest),
        None => false,
    })
}

/// The PHP app counted polls on its `api-changes` log channel. The client is the first 12 hex
/// digits of an HMAC of its IP under `APP_KEY`, so polls can be told apart without storing IPs.
fn count_request(request: &Request, since: Option<&Value>, resources: &[String], limit: u64, returned: usize) {
    let client = laravel::config().app.key.as_deref().and_then(|key| {
        let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).ok()?;
        mac.update(request.ip().to_string().as_bytes());
        Some(hex::encode(mac.finalize().into_bytes())[..12].to_owned())
    });
    let user_agent: String = request
        .header("user-agent")
        .unwrap_or_default()
        .chars()
        .take(200)
        .collect();

    tracing::info!(
        target: "api_changes",
        since = %since.map_or_else(|| "null".to_owned(), ToString::to_string),
        resource = %resources.join(","),
        limit,
        returned,
        client = client.as_deref().unwrap_or("null"),
        user_agent,
        "api-changes.request"
    );
}
