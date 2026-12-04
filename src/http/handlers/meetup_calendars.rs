use laravel::auth::Auth;
use laravel::db;
use laravel::prelude::*;
use laravel::time::SignedDuration;
use laravel::time::tz::TimeZone;
use laravel::validation::Sometimes;
use serde_json::Value;

use crate::http::redirect_page::RedirectPage;
use crate::ics::{self, Calendar};
use crate::localization::{self, Domain, languages};
use crate::models::{City, Country, Meetup, MeetupEvent, Tag, User};
use crate::php;

/// How long a cancelled event stays in the feed so subscribers learn about the cancellation.
const CANCELLED_FEED_WINDOW_DAYS: i64 = 30;
const UNKNOWN_COUNTRY_LABEL_LIMIT: usize = 8;

#[laravel::query]
pub struct CalendarFilters {
    meetup: Sometimes<Option<Value>>,
    my: Sometimes<Option<Value>>,
    country: Option<Value>,
    language: Option<Value>,
    timezone: Option<Value>,
}

/// The PHP app's `DownloadMeetupCalendar`: the upcoming events of one meetup, of the meetups in
/// `my[]`, or of all meetups, optionally of one country, as an iCalendar feed.
pub async fn show(
    Query(filters): Query<CalendarFilters>,
    auth: Auth<User>,
    request: Request,
) -> laravel::Result<Response> {
    let country =
        Some(php::trim(&php::query_string(filters.country.as_ref())).to_lowercase()).filter(|code| !code.is_empty());
    let language = Some(php::trim(&php::query_string(filters.language.as_ref())).to_lowercase())
        .filter(|language| languages::find(language).is_some());
    let country_ids = match &country {
        Some(code) => Some(
            Country::query()
                .filter(db::raw!("lower(code) = {code}"))
                .pluck(Country::id)
                .await?,
        ),
        None => None,
    };

    let mut fallback_image = Some((
        crate::http::url::to("img/einundzwanzig-horizontal.png"),
        Some("image/png".to_owned()),
    ));
    let meetup_ids = if let Some(meetup) = filters.meetup.present() {
        let Some(id) = meetup.as_ref().and_then(Value::as_str).and_then(php::filter::int) else {
            let rule = if is_blank(meetup.as_ref()) {
                "required"
            } else {
                "integer"
            };
            return back(&request, vec![("meetup".to_owned(), rule)]).await;
        };
        let meetup = Meetup::query()
            .with(Meetup::logo)
            .filter(Meetup::id.eq(id))
            .first()
            .await?;
        let meetup = meetup.ok_or_else(|| crate::http::model_not_found("Meetup", id))?;
        let url = meetup.logo_url().await?;
        fallback_image = php::truthy(Some(&url)).map(|url| {
            (
                url.to_owned(),
                meetup.logo.as_ref().and_then(|logo| logo.mime_type.clone()),
            )
        });
        Some(vec![id])
    } else if let Some(my) = filters.my.present() {
        let Some(mut ids) = meetup_list(my.as_ref()) else {
            return back(&request, meetup_list_errors(my.as_ref())).await;
        };
        if let Some(user) = auth.user().await? {
            let owned = Meetup::query()
                .has_where(Meetup::users, User::id.eq(user.id))
                .pluck(Meetup::id)
                .await?;
            ids.retain(|id| owned.contains(id));
        }
        Some(ids)
    } else {
        None
    };

    let name = calendar_name(language.as_deref(), country.as_deref(), country_ids.as_deref());
    let events = upcoming_events(meetup_ids, country_ids).await?;
    let (timezone_name, timezone) = timezone(&php::query_string(filters.timezone.as_ref()));
    let locale = language.clone().unwrap_or_else(localization::locale);

    let mut entries = Vec::with_capacity(events.len());
    for event in &events {
        entries.push(entry(event, &locale, fallback_image.as_ref()).await?);
    }
    let calendar = Calendar {
        name,
        timezone,
        timezone_name,
        events: entries,
    };

    Ok(calendar
        .render(laravel::now().timestamp())
        .with_header("content-type", "text/calendar; charset=utf-8"))
}

/// `my` passes `required|array` and each entry `integer`.
fn meetup_list(my: Option<&Value>) -> Option<Vec<i64>> {
    let entries: Vec<&Value> = match my? {
        Value::Array(entries) => entries.iter().collect(),
        Value::Object(entries) => entries.values().collect(),
        _ => return None,
    };
    if entries.is_empty() {
        return None;
    }

    entries
        .into_iter()
        .map(|entry| entry.as_str().and_then(php::filter::int))
        .collect()
}

/// `required`'s idea of a missing value: absent, `null`, a blank string or an empty list.
fn is_blank(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => true,
        Some(Value::String(text)) => text.trim().is_empty(),
        Some(Value::Array(items)) => items.is_empty(),
        Some(Value::Object(items)) => items.is_empty(),
        Some(_) => false,
    }
}

/// The rules `my` failed: `required`, `array`, or `integer` for each entry, keyed `my.<key>`.
fn meetup_list_errors(my: Option<&Value>) -> Vec<(String, &'static str)> {
    let entries: Vec<(String, &Value)> = match my {
        _ if is_blank(my) => return vec![("my".to_owned(), "required")],
        Some(Value::Array(entries)) => entries
            .iter()
            .enumerate()
            .map(|(key, entry)| (key.to_string(), entry))
            .collect(),
        Some(Value::Object(entries)) => entries.iter().map(|(key, entry)| (key.clone(), entry)).collect(),
        _ => return vec![("my".to_owned(), "array")],
    };

    entries
        .into_iter()
        .filter(|(_, entry)| entry.as_str().and_then(php::filter::int).is_none())
        .map(|(key, _)| (format!("my.{key}"), "integer"))
        .collect()
}

/// A failed validation: back where the client came from with the messages flashed, as
/// `$request->validate()` does. Unlike the PHP app, a referer on another site is not followed;
/// the client lands on the last portal page or the home page instead.
async fn back(request: &Request, failures: Vec<(String, &'static str)>) -> laravel::Result<Response> {
    let mut errors = serde_json::Map::new();
    for (field, rule) in failures {
        let message = localization::trans_with(&format!("validation.{rule}"), &[("attribute", &field)]).await?;
        errors.insert(field, Value::Array(vec![Value::String(message)]));
    }
    let session = request.session()?;
    session.flash("errors", serde_json::json!({ "default": errors }));

    let previous = request
        .header("referer")
        .filter(|referer| crate::http::redirect_page::stays_on_site(referer))
        .map(str::to_owned)
        .or_else(|| session.previous_url())
        .unwrap_or_else(|| crate::http::url::to("/"));

    Ok(RedirectPage::to(previous).into_response())
}

/// `visibleInCalendarFeed`: upcoming events, and cancelled ones for a while after they began.
async fn upcoming_events(
    meetup_ids: Option<Vec<i64>>,
    country_ids: Option<Vec<i64>>,
) -> laravel::Result<Vec<MeetupEvent>> {
    let now = laravel::now().timestamp();
    let window = now - SignedDuration::from_hours(CANCELLED_FEED_WINDOW_DAYS * 24);
    let city_ids = match country_ids {
        Some(country_ids) => Some(
            City::query()
                .filter(City::country_id.is_in(country_ids))
                .pluck(City::id)
                .await?,
        ),
        None => None,
    };

    MeetupEvent::query()
        .filter(
            (MeetupEvent::cancelled_at.is_null() & MeetupEvent::start.ge(now))
                | (!MeetupEvent::cancelled_at.is_null() & MeetupEvent::start.ge(window)),
        )
        .when_some(meetup_ids, |query, ids| query.filter(MeetupEvent::meetup_id.is_in(ids)))
        .when_some(city_ids, |query, ids| {
            query.has_where(MeetupEvent::meetup, Meetup::city_id.is_in(ids))
        })
        .with((
            MeetupEvent::meetup.with(Meetup::logo),
            MeetupEvent::tags.query(|tags| tags.order_by(Tag::order_column)),
        ))
        .get()
        .await
}

async fn entry(
    event: &MeetupEvent,
    locale: &str,
    fallback_image: Option<&(String, Option<String>)>,
) -> laravel::Result<ics::Event> {
    let meetup = &event.meetup;
    let image = match &*meetup.logo {
        Some(logo) => {
            let url = logo.url().await?;
            let mime = logo
                .mime_type
                .clone()
                .or_else(|| fallback_image.and_then(|(_, mime)| mime.clone()));
            php::truthy(Some(&url))
                .map(str::to_owned)
                .or_else(|| fallback_image.map(|(url, _)| url.clone()))
                .map(|url| (url, mime))
        }
        None => fallback_image.cloned(),
    };

    let tags = event
        .tags
        .iter()
        .map(|tag| format!("[{}]", tag.display_name(locale)))
        .collect::<Vec<_>>()
        .join(" ");
    let body = event
        .description
        .clone()
        .filter(|description| !php::trim(description).is_empty());
    let description = [Some(tags).filter(|tags| !tags.is_empty()), body]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();

    let osm = [event.osm_name.as_deref(), event.osm_address.as_deref()]
        .into_iter()
        .filter_map(php::truthy)
        .collect::<Vec<_>>()
        .join(", ");
    let free_text = event
        .location
        .as_deref()
        .map(php::trim)
        .filter(|location| !location.is_empty());
    let location = if osm.is_empty() {
        free_text.map(str::to_owned)
    } else {
        Some(osm)
    };

    Ok(ics::Event {
        uid: format!("meetup-event-{}@einundzwanzig.space", event.id),
        summary: php::truthy(event.title.as_deref()).unwrap_or(&meetup.name).to_owned(),
        starts: event.start,
        ends: event.end,
        description: (!description.is_empty()).then(|| description.join("\n\n")),
        cancelled: event.cancelled_at.is_some(),
        url: event.link_list().into_iter().next().map(|link| link.url),
        sequence: event.updated_at.map_or(0, |updated| updated.as_second()) + i64::from(event.calendar_sequence_offset),
        image,
        location,
    })
}

/// The requested zone if PHP lists it, else the portal's.
fn timezone(requested: &str) -> (String, TimeZone) {
    let requested = php::trim(requested);
    if let Some(zone) = ics::php_timezone(requested) {
        return (requested.to_owned(), zone);
    }

    let domain = Domain::current().timezone;
    match TimeZone::get(&domain) {
        Ok(zone) => (domain, zone),
        Err(_) => ("UTC".to_owned(), TimeZone::UTC),
    }
}

/// The language's calendar name or the portal's, marked when the country matches none.
fn calendar_name(language: Option<&str>, country: Option<&str>, country_ids: Option<&[i64]>) -> String {
    let name = language.and_then(languages::find).map_or_else(
        || Domain::current().app_name,
        |language| language.calendar_name.to_owned(),
    );

    let (Some(country), Some([])) = (country, country_ids) else {
        return name;
    };
    let label: String = country
        .chars()
        .filter(|char| char.is_ascii_lowercase() || char.is_ascii_digit() || *char == '-')
        .take(UNKNOWN_COUNTRY_LABEL_LIMIT)
        .collect();

    if label.is_empty() {
        format!("{name} (unknown country)")
    } else {
        format!("{name} (unknown country: {label})")
    }
}
