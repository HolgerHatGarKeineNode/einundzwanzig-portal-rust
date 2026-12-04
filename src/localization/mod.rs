//! Translations from `lang/`, ported from the PHP app's `lang/` directory: one `<locale>.json` of
//! sentence keys per locale, and the `auth`, `pagination`, `passwords`, `validation` and
//! `countries` groups as `<locale>/<group>.json`.
//!
//! The locale of a request lives in its context. The app locale is what `App::getLocale()`
//! returned in PHP; the translator locale is what `__()` used. They differ only on API routes,
//! where `SetApiLocale` switched the translator to English and left the app locale alone.

mod domain;
pub mod frontend;
pub mod languages;

use std::collections::HashMap;

use laravel::config::Section;
use laravel::container::singleton;
use laravel::embed::Embedded;
use laravel::str::Str;
use serde_json::Value;

pub use domain::{Domain, is_allowed_lang_country, preferred_lang_country, set_all_sessions};

use crate::config::localization::Localization;

/// The locales with a `lang/<locale>.json`.
pub const LOCALES: [&str; 9] = ["cs", "de", "en", "es", "hu", "lv", "nl", "pl", "pt"];

const GROUPS: [&str; 5] = ["auth", "countries", "pagination", "passwords", "validation"];
/// The PHP app's `SetTimezone` default for guests.
pub(crate) const GUEST_TIMEZONE: &str = "Europe/Berlin";

const APP_LOCALE: &str = "locale";
const TRANSLATOR_LOCALE: &str = "translator_locale";
const TIMEZONE: &str = "timezone";

static LANG: Embedded = laravel::embed!("lang");

/// The request's app locale, or `APP_LOCALE` outside a request that set one.
pub fn locale() -> String {
    laravel::context::get_hidden(APP_LOCALE)
        .unwrap_or_else(|| laravel::config().section::<Localization>().locale.clone())
}

/// PHP's `App::setLocale`, which switches the translator as well.
pub fn set_locale(locale: &str) {
    laravel::context::add_hidden(APP_LOCALE, locale);
    laravel::context::add_hidden(TRANSLATOR_LOCALE, locale);
}

/// PHP's `Lang::setLocale`, which leaves the app locale alone.
pub fn set_translator_locale(locale: &str) {
    laravel::context::add_hidden(TRANSLATOR_LOCALE, locale);
}

pub fn translator_locale() -> String {
    laravel::context::get_hidden(TRANSLATOR_LOCALE).unwrap_or_else(locale)
}

/// The timezone dates are shown in: the user's on web pages, UTC (the PHP `app.timezone`) elsewhere.
pub fn timezone() -> String {
    laravel::context::get_hidden(TIMEZONE).unwrap_or_else(|| "UTC".to_owned())
}

pub fn set_timezone(timezone: &str) {
    laravel::context::add_hidden(TIMEZONE, timezone);
}

/// PHP's `__($key)` in the translator locale.
pub async fn trans(key: &str) -> laravel::Result<String> {
    trans_with(key, &[]).await
}

/// PHP's `__($key, $replace)`: `:name` becomes the value, `:Name` and `:NAME` its capitalized and
/// uppercase forms.
pub async fn trans_with(key: &str, replace: &[(&str, &str)]) -> laravel::Result<String> {
    let translator = laravel::resolve::<Translator>().await?;
    let line = translator.line(&translator_locale(), key).unwrap_or(key);

    Ok(make_replacements(line, replace))
}

/// Every translation file, parsed once per process.
pub struct Translator {
    fallback_locale: String,
    sentences: HashMap<&'static str, HashMap<String, String>>,
    groups: HashMap<&'static str, HashMap<&'static str, Value>>,
}

#[singleton]
async fn translator(config: Section<Localization>) -> laravel::Result<Translator> {
    let mut sentences = HashMap::new();
    let mut groups = HashMap::new();

    for locale in LOCALES {
        sentences.insert(locale, parse(&format!("{locale}.json"))?.unwrap_or_default());
        let mut locale_groups = HashMap::new();
        for group in GROUPS {
            if let Some(lines) = parse(&format!("{locale}/{group}.json"))? {
                locale_groups.insert(group, lines);
            }
        }
        groups.insert(locale, locale_groups);
    }

    Ok(Translator {
        fallback_locale: config.fallback_locale.clone(),
        sentences,
        groups,
    })
}

pub(crate) fn parse<T: serde::de::DeserializeOwned>(path: &str) -> laravel::Result<Option<T>> {
    let Some(bytes) = LANG.get(path) else {
        return Ok(None);
    };

    serde_json::from_slice(bytes)
        .map(Some)
        .map_err(|error| laravel::Error::msg(format!("lang/{path} is not valid JSON: {error}")))
}

impl Translator {
    /// Laravel's `Translator::get`: the sentence key in the locale itself, then the `group.item`
    /// key in the locale and in the fallback locale. An empty sentence counts as missing.
    pub fn line(&self, locale: &str, key: &str) -> Option<&str> {
        if let Some(line) = self.sentences.get(locale).and_then(|lines| lines.get(key)) {
            return Some(line.as_str()).filter(|line| !line.is_empty());
        }

        self.group_line(locale, key)
            .or_else(|| self.group_line(&self.fallback_locale, key))
    }

    /// Laravel's `Translator::hasForLocale`: the locale's JSON file lists the key (even with an empty line), or one
    /// of its group files has it.
    pub fn has(&self, locale: &str, key: &str) -> bool {
        self.sentences.get(locale).is_some_and(|lines| lines.contains_key(key))
            || self.group_line(locale, key).is_some()
    }

    pub fn fallback_locale(&self) -> &str {
        &self.fallback_locale
    }

    fn group_line(&self, locale: &str, key: &str) -> Option<&str> {
        let (group, item) = key.split_once('.')?;
        let lines = self.groups.get(locale)?.get(group)?;
        item.split('.')
            .try_fold(lines, |value, segment| value.get(segment))?
            .as_str()
    }
}

/// PHP's `strtr` with Laravel's three forms of each placeholder; the longest match wins and a
/// replaced value is never scanned again.
fn make_replacements(line: &str, replace: &[(&str, &str)]) -> String {
    if replace.is_empty() {
        return line.to_owned();
    }

    let pairs: Vec<(String, String)> = replace
        .iter()
        .flat_map(|(key, value)| {
            [
                (format!(":{}", key.upper_first()), value.upper_first()),
                (format!(":{}", key.to_uppercase()), value.to_uppercase()),
                (format!(":{key}"), (*value).to_owned()),
            ]
        })
        .collect();

    let mut output = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(position) = rest.find(':') {
        output.push_str(&rest[..position]);
        rest = &rest[position..];

        let longest = pairs
            .iter()
            .filter(|(from, _)| rest.starts_with(from.as_str()))
            .max_by_key(|(from, _)| from.len());
        match longest {
            Some((from, to)) => {
                output.push_str(to);
                rest = &rest[from.len()..];
            }
            None => {
                output.push(':');
                rest = &rest[1..];
            }
        }
    }
    output.push_str(rest);

    output
}
