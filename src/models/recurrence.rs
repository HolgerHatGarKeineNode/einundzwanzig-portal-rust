//! The PHP app's `ExpandRecurrenceSeries`: the start times of a recurring meetup event, computed
//! on wall-clock time in the app's timezone (UTC) with Carbon's arithmetic.

use laravel::time::civil::{Date, DateTime};
use laravel::time::{ToSpan, Weekday};

use crate::models::RecurrenceType;

/// `ExpandRecurrenceSeries::MAX_OCCURRENCES`.
pub const MAX_OCCURRENCES: usize = 100;

/// Every occurrence from `start` up to and including `end`, at most [`MAX_OCCURRENCES`].
///
/// A named weekday together with a position (`second`, `letzter`, ...) means that weekday of
/// every `interval`-th month; a weekday alone moves a weekly series to that day.
pub fn expand(
    start: DateTime,
    end: DateTime,
    kind: RecurrenceType,
    day_of_week: Option<&str>,
    day_position: Option<&str>,
    interval: Option<i64>,
) -> Vec<DateTime> {
    let interval = interval.unwrap_or(1).max(1);
    let (day_of_week, day_position) = (
        day_of_week.filter(|day| truthy(day)),
        day_position.filter(|day| truthy(day)),
    );

    if let (Some(day), Some(position)) = (day_of_week, day_position) {
        return monthly_by_position(start, end, day, position, interval);
    }

    let mut cursor = start;
    if kind == RecurrenceType::Weekly
        && let Some(weekday) = day_of_week.and_then(weekday)
    {
        while cursor.weekday() != weekday {
            cursor = add_days(cursor, 1);
        }
    }

    let mut dates = Vec::new();
    while cursor <= end && dates.len() < MAX_OCCURRENCES {
        dates.push(cursor);
        cursor = match kind {
            RecurrenceType::Daily => add_days(cursor, interval),
            RecurrenceType::Weekly => add_days(cursor, interval * 7),
            RecurrenceType::Yearly => add_months(cursor, interval * 12),
            RecurrenceType::Monthly | RecurrenceType::Custom => add_months(cursor, interval),
        };
    }

    dates
}

/// `customRecurrence`.
fn monthly_by_position(start: DateTime, end: DateTime, day: &str, position: &str, interval: i64) -> Vec<DateTime> {
    let mut dates = Vec::new();
    let mut cursor = start.date().first_of_month().at(0, 0, 0, 0);

    while cursor <= end && dates.len() < MAX_OCCURRENCES {
        let Some(occurrence) = find_occurrence(cursor.date(), day, position).filter(|date| *date <= end) else {
            break;
        };
        let with_time = occurrence.date().to_datetime(start.time());
        if with_time >= start {
            dates.push(with_time);
        }
        cursor = add_months(cursor, interval);
    }

    dates
}

/// `findOccurrence`: the month's weekday at the position, at midnight. Names it doesn't know give
/// the first of the month; a fifth weekday doesn't exist.
fn find_occurrence(month: Date, day: &str, position: &str) -> Option<DateTime> {
    let (Some(weekday), Some(position)) = (weekday(day), position_number(position)) else {
        return Some(month.at(0, 0, 0, 0));
    };

    // Position -1 is the month's last such weekday.
    let date = month.nth_weekday_of_month(position, weekday).ok()?;

    Some(date.at(0, 0, 0, 0))
}

/// PHP truthiness of a non-null string, as `if ($dayOfWeek && $dayPosition)` reads it.
fn truthy(text: &str) -> bool {
    !text.is_empty() && text != "0"
}

fn weekday(day: &str) -> Option<Weekday> {
    Some(match day.to_lowercase().as_str() {
        "monday" | "montag" => Weekday::Monday,
        "tuesday" | "dienstag" => Weekday::Tuesday,
        "wednesday" | "mittwoch" => Weekday::Wednesday,
        "thursday" | "donnerstag" => Weekday::Thursday,
        "friday" | "freitag" => Weekday::Friday,
        "saturday" | "samstag" => Weekday::Saturday,
        "sunday" | "sonntag" => Weekday::Sunday,
        _ => return None,
    })
}

fn position_number(position: &str) -> Option<i8> {
    Some(match position.to_lowercase().as_str() {
        "first" | "erster" => 1,
        "second" | "zweiter" => 2,
        "third" | "dritter" => 3,
        "fourth" | "vierter" => 4,
        "last" | "letzter" => -1,
        _ => return None,
    })
}

fn add_days(date: DateTime, days: i64) -> DateTime {
    date.checked_add(days.days()).unwrap_or(DateTime::MAX)
}

/// Carbon's `addMonths`, which overflows: January 31st plus one month is March 3rd (2nd in a leap
/// year), not February's last day.
pub fn add_months(date: DateTime, months: i64) -> DateTime {
    let index = i64::from(date.year()) * 12 + i64::from(date.month()) - 1 + months;
    let (Ok(year), Ok(month)) = (
        i16::try_from(index.div_euclid(12)),
        i8::try_from(index.rem_euclid(12) + 1),
    ) else {
        return DateTime::MAX;
    };
    let Ok(first) = Date::new(year, month, 1) else {
        return DateTime::MAX;
    };

    add_days(first.to_datetime(date.time()), i64::from(date.day()) - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> DateTime {
        text.parse().unwrap()
    }

    fn texts(dates: &[DateTime]) -> Vec<String> {
        dates
            .iter()
            .map(|date| date.strftime("%Y-%m-%d %H:%M").to_string())
            .collect()
    }

    #[test]
    fn weekly_series_ends_at_midnight_of_the_end_date() {
        let dates = expand(
            at("2030-05-14T19:00"),
            at("2030-06-04T00:00"),
            RecurrenceType::Weekly,
            None,
            None,
            None,
        );

        assert_eq!(
            texts(&dates),
            ["2030-05-14 19:00", "2030-05-21 19:00", "2030-05-28 19:00"]
        );
    }

    #[test]
    fn months_overflow_like_carbon() {
        let dates = expand(
            at("2030-01-31T18:00"),
            at("2030-05-01T00:00"),
            RecurrenceType::Monthly,
            None,
            None,
            Some(1),
        );

        assert_eq!(
            texts(&dates),
            ["2030-01-31 18:00", "2030-03-03 18:00", "2030-04-03 18:00"]
        );
    }

    #[test]
    fn weekday_alone_moves_a_weekly_series() {
        let dates = expand(
            at("2030-05-14T19:00"),
            at("2030-05-31T23:59"),
            RecurrenceType::Weekly,
            Some("Freitag"),
            None,
            None,
        );

        assert_eq!(
            texts(&dates),
            ["2030-05-17 19:00", "2030-05-24 19:00", "2030-05-31 19:00"]
        );
    }

    #[test]
    fn weekday_and_position_pick_that_day_of_each_month() {
        let dates = expand(
            at("2030-05-20T19:30"),
            at("2030-08-31T00:00"),
            RecurrenceType::Custom,
            Some("tuesday"),
            Some("letzter"),
            Some(1),
        );

        assert_eq!(
            texts(&dates),
            [
                "2030-05-28 19:30",
                "2030-06-25 19:30",
                "2030-07-30 19:30",
                "2030-08-27 19:30"
            ]
        );
    }

    #[test]
    fn an_occurrence_before_the_start_is_skipped_but_counts_as_a_month() {
        let dates = expand(
            at("2030-05-20T19:30"),
            at("2030-07-31T00:00"),
            RecurrenceType::Monthly,
            Some("monday"),
            Some("first"),
            None,
        );

        assert_eq!(texts(&dates), ["2030-06-03 19:30", "2030-07-01 19:30"]);
    }

    #[test]
    fn unknown_names_fall_back_to_the_first_of_the_month() {
        let dates = expand(
            at("2030-05-01T19:30"),
            at("2030-06-30T00:00"),
            RecurrenceType::Monthly,
            Some("someday"),
            Some("first"),
            None,
        );

        assert_eq!(texts(&dates), ["2030-05-01 19:30", "2030-06-01 19:30"]);
    }

    #[test]
    fn a_series_stops_at_one_hundred() {
        let dates = expand(
            at("2030-01-01T10:00"),
            at("2031-12-31T00:00"),
            RecurrenceType::Daily,
            None,
            None,
            None,
        );

        assert_eq!(dates.len(), MAX_OCCURRENCES);
    }
}
