use laravel::prelude::*;
use laravel::time::ToSpan;
use laravel::time::civil::{Date, DateTime};
use laravel::time::tz::TimeZone;

use crate::http::handlers::meetup_events::{events, requested_locale};
use crate::http::requests::meetup_event_list;

/// The events from `{date}` to the end of its month, narrowed by the query filters of the bare
/// list, as the PHP app's `MeetupEventController::month` answers `GET /api/meetup-events/{date}`.
pub async fn show(Params(date): Params<String>, request: Request) -> laravel::Result<Response> {
    let filters = match meetup_event_list::validate(&request).await? {
        Ok(filters) => filters,
        Err(refusal) => return Ok(refusal),
    };
    let locale = requested_locale(filters.locale.as_ref(), request.header("accept-language"));
    let Some(from) = parse(&date) else {
        let message = crate::localization::trans("Ungültiges Datum. Erwartet wird das Format Y-m-d.").await?;
        return Err(laravel::abort_with(400, message));
    };

    // Carbon's `endOfMonth()` is the month's last microsecond.
    let start = TimeZone::UTC.to_timestamp(from)?;
    let end = TimeZone::UTC.to_timestamp(from.date().last_of_month().at(23, 59, 59, 999_999_000))?;

    Ok(Json(events(Some((start, end)), &filters, locale.as_deref()).await?).into_response())
}

/// The part of `Carbon::parse` (PHP's date parser) that callers of this route send, in UTC:
/// `Y-m-d`, where a day past the month's end rolls over into the next month, `Y-m-d` with a
/// time, `today`, `tomorrow`, `yesterday` and `now`, and four digits, which PHP reads as `Hi`
/// of today rather than as a year.
fn parse(text: &str) -> Option<DateTime> {
    let now = TimeZone::UTC.to_datetime(laravel::now().timestamp());
    let today = now.date().at(0, 0, 0, 0);

    match text.to_ascii_lowercase().as_str() {
        "now" => return Some(now),
        "today" | "midnight" => return Some(today),
        "tomorrow" => return today.checked_add(1.day()).ok(),
        "yesterday" => return today.checked_sub(1.day()).ok(),
        _ => {}
    }

    if text.len() == 4 && text.bytes().all(|byte| byte.is_ascii_digit()) {
        let (hour, minute) = (text[..2].parse::<i8>().ok()?, text[2..].parse::<i8>().ok()?);
        return (hour < 24 && minute < 60).then(|| today.date().at(hour, minute, 0, 0));
    }

    let (date, time) = match text.split_once(['T', 't', ' ']) {
        Some((date, time)) => (date, Some(time)),
        None => (text, None),
    };
    let day = calendar_day(date)?;
    let Some(time) = time else {
        return Some(day.at(0, 0, 0, 0));
    };
    let mut parts = time
        .split(':')
        .map(|part| part.parse::<i8>().ok().filter(|_| part.len() == 2));
    let (hour, minute) = (parts.next()??, parts.next()??);
    let second = parts.next().unwrap_or(Some(0))?;
    if parts.next().is_some() || hour > 23 || minute > 59 || second > 59 {
        return None;
    }

    Some(day.at(hour, minute, second, 0))
}

/// `Y-m-d` with months 1 to 12 and days 1 to 31, a day past the month's end counting on.
fn calendar_day(date: &str) -> Option<Date> {
    let mut parts = date.split('-');
    let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
    let number = |part: &str, widths: std::ops::RangeInclusive<usize>| {
        (widths.contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit()))
            .then(|| part.parse::<i16>().ok())
            .flatten()
    };
    let (year, month, day) = (number(year, 4..=4)?, number(month, 1..=2)?, number(day, 1..=2)?);

    if parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }

    Date::new(year, month as i8, 1)
        .ok()?
        .checked_add((i32::from(day) - 1).days())
        .ok()
}
