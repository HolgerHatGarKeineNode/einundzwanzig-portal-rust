//! The string forms Carbon gives a UTC date, which the PHP API emits byte for byte.

use laravel::time::{Dates, Timestamp};

/// `now()` as Eloquent stores it: `Y-m-d H:i:s`, without the microseconds.
pub fn stored_now() -> laravel::Result<Timestamp> {
    Ok(Timestamp::from_second(laravel::now().timestamp().as_second())?)
}

/// Carbon's `toJSON()`, the form a date attribute takes in a serialized model.
pub fn json(timestamp: &Timestamp) -> String {
    timestamp.format("%Y-%m-%dT%H:%M:%S%.6fZ")
}

/// Carbon's `toIso8601String()` of a UTC date.
pub fn iso8601(timestamp: &Timestamp) -> String {
    timestamp.format("%Y-%m-%dT%H:%M:%S+00:00")
}

/// The `Y-m-d H:i:s` text PDO returns for a `timestamp(0)` column, as in `withMin` aggregates.
pub fn sql(timestamp: &Timestamp) -> String {
    timestamp.format("%Y-%m-%d %H:%M:%S")
}

/// Carbon's `format('Y-m-d H:i')`.
pub fn minute(timestamp: &Timestamp) -> String {
    timestamp.format("%Y-%m-%d %H:%M")
}

/// The absolute dates Laravel's `date` rule accepts (`strtotime` succeeds and `date_parse` gives a
/// real calendar day) in the forms API clients send: `Y-m-d`, then optionally a `T` or space,
/// `H:i`, `:s`, a fraction, and `Z` or an offset. As the `datetime` cast stores them, the result
/// is the wall-clock time; an offset is accepted and dropped.
pub fn parse(text: &str) -> Option<laravel::time::civil::DateTime> {
    let (date, time) = match text.split_once(['T', 't', ' ']) {
        Some((date, time)) => (date, Some(time)),
        None => (text, None),
    };
    let mut parts = date.splitn(3, '-');
    let year = parts.next().filter(|part| part.len() == 4)?.parse::<i16>().ok()?;
    let month = parts
        .next()
        .filter(|part| (1..=2).contains(&part.len()))?
        .parse::<i8>()
        .ok()?;
    let day = parts
        .next()
        .filter(|part| (1..=2).contains(&part.len()))?
        .parse::<i8>()
        .ok()?;
    let date = laravel::time::civil::Date::new(year, month, day).ok()?;
    let Some(time) = time else {
        return Some(date.at(0, 0, 0, 0));
    };

    let time = time.trim_end_matches(['Z', 'z']);
    let time = match time.rfind(['+', '-']) {
        Some(index) => {
            let offset = &time[index + 1..];
            let valid =
                matches!(offset.len(), 2 | 4 | 5) && offset.bytes().filter(|b| *b != b':').all(|b| b.is_ascii_digit());
            if !valid {
                return None;
            }
            &time[..index]
        }
        None => time,
    };
    let (clock, fraction) = match time.split_once('.') {
        Some((clock, fraction)) if !fraction.is_empty() && fraction.bytes().all(|b| b.is_ascii_digit()) => {
            (clock, Some(fraction))
        }
        Some(_) => return None,
        None => (time, None),
    };
    let mut fields = clock.split(':');
    let mut field = |optional: bool| -> Option<Option<i8>> {
        match fields.next() {
            None if optional => Some(None),
            None => None,
            Some(part) if part.len() == 2 && part.bytes().all(|b| b.is_ascii_digit()) => Some(part.parse().ok()),
            Some(_) => None,
        }
    };
    let hour = field(false)??;
    let minute = field(false)??;
    let second = field(true)?.unwrap_or(0);
    if fields.next().is_some() || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let nanos = fraction.map_or(0, |fraction| {
        let digits: String = fraction.chars().chain(std::iter::repeat('0')).take(9).collect();
        digits.parse::<i32>().unwrap_or(0)
    });

    Some(date.at(hour, minute, second, nanos))
}
