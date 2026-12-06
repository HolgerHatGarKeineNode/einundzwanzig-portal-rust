use std::sync::LazyLock;

use laravel::time::tz::TimeZone;
use laravel::time::{SignedDuration, Timestamp};

/// `DateTimeZone::listIdentifiers()` of the PHP the app ran on (8.5, timezonedb 2026.6): the
/// identifiers a feed's `timezone` may name. Aliases such as `US/Eastern` aren't among them.
static PHP_IDENTIFIERS: LazyLock<Vec<&str>> = LazyLock::new(|| include_str!("php_timezones.txt").lines().collect());

/// The identifiers themselves, in PHP's order, for the calendar picker.
pub fn php_timezones() -> &'static [&'static str] {
    &PHP_IDENTIFIERS
}

/// The zone for an identifier PHP lists, or `None` for anything else.
pub fn php_timezone(identifier: &str) -> Option<TimeZone> {
    PHP_IDENTIFIERS
        .contains(&identifier)
        .then(|| TimeZone::get(identifier).ok())
        .flatten()
}

/// `Timezone` with the entries of `TimezoneTransitionsResolver` for dates from `first` to `last`.
pub(super) fn component(name: &str, zone: &TimeZone, first: Timestamp, last: Timestamp) -> Vec<String> {
    let begin = first - SignedDuration::from_hours(270 * 24);
    let end = last + SignedDuration::from_hours(185 * 24);

    // `DateTimeZone::getTransitions`: the state at `begin`, then each change before `end`.
    let initial = zone.to_offset_info(begin);
    let mut states = vec![(begin, initial.offset().seconds(), initial.dst().is_dst())];
    states.extend(
        zone.following(begin)
            .take_while(|transition| transition.timestamp() < end)
            .map(|transition| {
                (
                    transition.timestamp(),
                    transition.offset().seconds(),
                    transition.dst().is_dst(),
                )
            }),
    );
    if states.len() == 1 {
        states.push(states[0]);
    }

    let mut lines = vec!["BEGIN:VTIMEZONE".to_owned(), format!("TZID:{}", super::text(name))];
    for pair in states.windows(2) {
        let ((_, before, _), (at, after, dst)) = (pair[0], pair[1]);
        let kind = if dst { "DAYLIGHT" } else { "STANDARD" };
        // The wall-clock time the change happens at, under the offset before it.
        let onset = TimeZone::UTC.to_datetime(at + SignedDuration::from_secs(i64::from(before)));
        lines.extend([
            format!("BEGIN:{kind}"),
            format!("DTSTART:{}", onset.strftime("%Y%m%dT%H%M%S")),
            format!("TZOFFSETFROM:{}", offset(before)),
            format!("TZOFFSETTO:{}", offset(after)),
            format!("END:{kind}"),
        ]);
    }
    lines.push("END:VTIMEZONE".to_owned());
    lines
}

/// RFC 5545's UTC offset: `+HHMM`, or `+HHMMSS` when there are seconds. The PHP app floored the
/// hours, so -03:30 read `-0430` (owner decision B1, P9 WP4).
fn offset(seconds: i32) -> String {
    let sign = if seconds < 0 { '-' } else { '+' };
    let seconds = seconds.unsigned_abs();
    let hours_minutes = format!("{sign}{:02}{:02}", seconds / 3600, seconds / 60 % 60);

    match seconds % 60 {
        0 => hours_minutes,
        rest => format!("{hours_minutes}{rest:02}"),
    }
}

#[cfg(test)]
mod tests {
    use super::offset;

    #[test]
    fn offsets_are_exact() {
        assert_eq!(offset(0), "+0000");
        assert_eq!(offset(3600), "+0100");
        assert_eq!(offset(-12_600), "-0330");
        assert_eq!(offset(-9_000), "-0230");
        assert_eq!(offset(19_800), "+0530");
        assert_eq!(offset(-3_600), "-0100");
        assert_eq!(offset(3_208), "+005328");
        assert_eq!(offset(-1), "-000001");
    }
}
