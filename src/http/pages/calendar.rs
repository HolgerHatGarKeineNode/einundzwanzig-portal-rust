//! `<x-calendar-stream-picker>`: the ICS feed URL and the defaults the visitor already chose.

use serde::Serialize;

use super::Visit;
use crate::localization::{Domain, languages};
use crate::models::Country;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarStream {
    pub base_url: String,
    pub countries: Vec<CountryEntry>,
    pub languages: Vec<LanguageEntry>,
    pub timezones: &'static [&'static str],
    pub defaults: Defaults,
}

#[derive(Debug, Clone, Serialize)]
pub struct CountryEntry {
    pub code: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LanguageEntry {
    pub code: &'static str,
    pub name: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct Defaults {
    pub country: String,
    pub language: &'static str,
    pub timezone: String,
}

/// The picker for the feed of all meetups, or of one meetup on its own pages.
pub async fn stream(visit: &Visit, meetup_id: Option<i64>) -> laravel::Result<CalendarStream> {
    let countries = Country::query()
        .order_by(Country::name.asc())
        .get()
        .await?
        .into_iter()
        .map(|country| CountryEntry {
            code: country.code,
            name: country.name,
        })
        .collect();
    let language = visit.lang_country.split('-').next().unwrap_or_default().to_lowercase();
    // A signed-in viewer's own timezone, as `Timezone\Chooser`; a guest has only the domain's.
    let timezone = visit
        .user
        .as_ref()
        .map(|user| user.timezone.clone())
        .filter(|timezone| !timezone.is_empty())
        .unwrap_or_else(|| Domain::current().timezone);
    let base_url = match meetup_id {
        Some(id) => crate::http::url::to(&format!("stream-calendar?meetup={id}")),
        None => crate::http::url::to("stream-calendar"),
    };

    Ok(CalendarStream {
        base_url,
        countries,
        languages: languages::LANGUAGES
            .iter()
            .map(|language| LanguageEntry {
                code: language.code,
                name: language.name,
            })
            .collect(),
        timezones: crate::ics::php_timezones(),
        defaults: Defaults {
            country: visit.country.to_lowercase(),
            language: languages::find(&language).map_or("en", |language| language.code),
            timezone,
        },
    })
}
