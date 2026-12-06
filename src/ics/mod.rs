//! iCalendar feeds written the way the PHP app's `spatie/icalendar-generator` 3.3 writes them: one
//! VTIMEZONE for the zone the dates use, holding its transitions from 270 days before its first
//! date to 185 days after its last. Unlike spatie, a UTC date needs no VTIMEZONE and offsets are
//! exact (owner decision B1, P9 WP4).

mod timezone;

use laravel::time::Timestamp;
use laravel::time::civil::DateTime;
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

        let local_dates = self
            .events
            .iter()
            .flat_map(|event| [Some(event.starts), event.ends])
            .flatten()
            .filter(|at| self.local(*at).is_some())
            .map(|at| Timestamp::from_second(at.as_second()).unwrap_or(at))
            .collect::<Vec<_>>();
        if let (Some(first), Some(last)) = (local_dates.iter().min(), local_dates.iter().max()) {
            lines.extend(timezone::component(&self.timezone_name, &self.timezone, *first, *last));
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

    /// A local time with its `TZID`, or a UTC time marked `Z`.
    fn date_time(&self, name: &str, at: Timestamp) -> String {
        match self.local(at) {
            Some(local) => format!(
                "{name};TZID={}:{}",
                parameter(&self.timezone_name),
                local.strftime("%Y%m%dT%H%M%S")
            ),
            None => format!("{name}:{}Z", TimeZone::UTC.to_datetime(at).strftime("%Y%m%dT%H%M%S")),
        }
    }

    /// The wall-clock time `at` is written as, or `None` for a time written in UTC: in the `UTC` zone,
    /// and the second pass of an hour the zone repeats, since a repeated local time means its first
    /// pass (RFC 5545 3.3.5).
    fn local(&self, at: Timestamp) -> Option<DateTime> {
        if self.timezone_name == "UTC" {
            return None;
        }
        let local = self.timezone.to_datetime(at);
        let first_pass = self.timezone.to_ambiguous_timestamp(local).earlier().ok()?;

        (first_pass == at).then_some(local)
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
