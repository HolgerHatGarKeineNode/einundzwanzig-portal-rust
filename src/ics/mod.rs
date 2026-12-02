//! iCalendar feeds written the way the PHP app's `spatie/icalendar-generator` 3.3 writes them. No
//! crate reproduces its timezone components: one VTIMEZONE per zone a date uses, holding that
//! zone's transitions from 270 days before its first date to 185 days after its last.

mod timezone;

use laravel::time::Timestamp;
use laravel::time::tz::TimeZone;

pub use timezone::{php_timezone, php_timezones};

/// A `VCALENDAR` whose events all start in one time zone.
pub struct Calendar {
    pub name: String,
    pub timezone: TimeZone,
    /// The PHP identifier of `timezone`, which `TZID` carries.
    pub timezone_name: String,
    pub events: Vec<Event>,
}

pub struct Event {
    pub uid: String,
    pub summary: String,
    pub starts: Timestamp,
    pub ends: Option<Timestamp>,
    pub description: Option<String>,
    pub cancelled: bool,
    pub url: Option<String>,
    /// Left out when zero, as spatie does.
    pub sequence: i64,
    /// A badge image: its URL and, when known, its MIME type.
    pub image: Option<(String, Option<String>)>,
    pub location: Option<String>,
}

impl Calendar {
    /// The calendar, with every event stamped at `now`.
    pub fn render(&self, now: Timestamp) -> String {
        let now = Timestamp::from_second(now.as_second()).unwrap_or(now);
        let mut lines = vec![
            "BEGIN:VCALENDAR".to_owned(),
            "VERSION:2.0".to_owned(),
            "PRODID:-//EINUNDZWANZIG//Portal//DE".to_owned(),
            format!("NAME:{}", text(&self.name)),
            format!("X-WR-CALNAME:{}", text(&self.name)),
        ];

        let utc = TimeZone::UTC;
        let mut zones: Vec<(&str, &TimeZone, Timestamp, Timestamp)> = Vec::new();
        for event in &self.events {
            for at in [Some(event.starts), event.ends].into_iter().flatten() {
                widen(&mut zones, &self.timezone_name, &self.timezone, at);
            }
            widen(&mut zones, "UTC", &utc, now);
        }
        for (name, zone, first, last) in zones {
            lines.extend(timezone::component(name, zone, first, last));
        }

        for event in &self.events {
            lines.extend(self.event_lines(event, now));
        }
        lines.push("END:VCALENDAR".to_owned());

        lines
            .iter()
            .flat_map(|line| fold(line))
            .collect::<Vec<_>>()
            .join("\r\n")
    }

    fn event_lines(&self, event: &Event, now: Timestamp) -> Vec<String> {
        let mut lines = vec![
            "BEGIN:VEVENT".to_owned(),
            format!("UID:{}", text(&event.uid)),
            format!("DTSTAMP:{}Z", now.strftime("%Y%m%dT%H%M%S")),
            self.date_time("DTSTART", event.starts),
        ];
        if let Some(ends) = event.ends {
            lines.push(self.date_time("DTEND", ends));
        }
        lines.push(format!("SUMMARY:{}", text(&event.summary)));
        if let Some(description) = &event.description {
            lines.push(format!("DESCRIPTION:{}", text(description)));
        }
        lines.push(format!(
            "STATUS:{}",
            if event.cancelled { "CANCELLED" } else { "CONFIRMED" }
        ));
        if let Some(url) = &event.url {
            lines.push(format!("URL:{}", uri(url)));
        }
        if event.sequence != 0 {
            lines.push(format!("SEQUENCE:{}", event.sequence));
        }
        if let Some((url, mime)) = &event.image {
            let mime = mime
                .as_deref()
                .map(|mime| format!(";FMTTYPE={}", parameter(mime)))
                .unwrap_or_default();
            lines.push(format!("IMAGE;VALUE=URI{mime};DISPLAY=BADGE:{}", uri(url)));
        }
        if let Some(location) = &event.location {
            lines.push(format!("LOCATION:{}", text(location)));
        }
        lines.push("END:VEVENT".to_owned());
        lines
    }

    /// A local time with its `TZID`, or a UTC time marked `Z` in the `UTC` zone.
    fn date_time(&self, name: &str, at: Timestamp) -> String {
        let local = self.timezone.to_datetime(at).strftime("%Y%m%dT%H%M%S");

        if self.timezone_name == "UTC" {
            format!("{name}:{local}Z")
        } else {
            format!("{name};TZID={}:{local}", parameter(&self.timezone_name))
        }
    }
}

/// `TimezoneRangeCollection::addEntry`: the earliest and latest date per zone, in first-use order.
fn widen<'a>(
    zones: &mut Vec<(&'a str, &'a TimeZone, Timestamp, Timestamp)>,
    name: &'a str,
    zone: &'a TimeZone,
    at: Timestamp,
) {
    let at = Timestamp::from_second(at.as_second()).unwrap_or(at);
    match zones.iter_mut().find(|(known, ..)| *known == name) {
        Some((_, _, first, last)) => {
            *first = (*first).min(at);
            *last = (*last).max(at);
        }
        None => zones.push((name, zone, at, at)),
    }
}

/// `TextProperty::getValue`.
fn text(value: &str) -> String {
    value
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace(',', "\\,")
        .replace(';', "\\;")
        .replace('\n', "\\n")
}

/// `Parameter::getValue`: RFC 5545 escapes, then RFC 6868's.
fn parameter(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace(',', "\\,")
        .replace(';', "\\;")
        .replace('^', "^^")
        .replace('"', "^'")
        .replace('\n', "^n")
}

/// `UriProperty::getValue`: the URI if PHP's `FILTER_VALIDATE_URL` accepts it, else nothing.
fn uri(value: &str) -> &str {
    if crate::php::filter::url(value) { value } else { "" }
}

/// `ComponentBuilder::chipLine`: lines of at most 75 bytes, cut between characters, each
/// continuation starting with a space.
fn fold(line: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut rest = line.to_owned();
    while rest.len() > 75 {
        let cut = (0..=75).rev().find(|&index| rest.is_char_boundary(index)).unwrap_or(75);
        lines.push(rest[..cut].to_owned());
        rest = format!(" {}", &rest[cut..]);
    }
    lines.push(rest);
    lines
}
