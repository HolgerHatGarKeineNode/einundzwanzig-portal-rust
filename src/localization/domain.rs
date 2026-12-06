use std::sync::LazyLock;

use laravel::session::Session;
use regex::Regex;
use serde::{Deserialize, Serialize};

/// What the PHP app's `DomainMiddleware` derives from the host each portal is served under.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Domain {
    pub locale: String,
    pub lang_country: String,
    pub app_name: String,
    pub timezone: String,
    /// The country of the default routes; the locale where the language names the country too.
    pub country: String,
    /// Only `portal.bitcoindiana.org` builds its default routes as `/{country}/{region}/…`.
    pub region: Option<String>,
}

const FALLBACK_HOST: &str = "portal.einundzwanzig.space";
const CONTEXT_KEY: &str = "domain";

/// One row of the PHP app's `DomainMiddleware` table.
struct Portal {
    host: &'static str,
    locale: &'static str,
    lang_country: &'static str,
    app_name: &'static str,
    timezone: &'static str,
    country: Option<&'static str>,
    region: Option<&'static str>,
}

const PORTALS: [Portal; 7] = [
    Portal {
        host: "portal.einundzwanzig.space",
        locale: "de",
        lang_country: "de-DE",
        app_name: "EINUNDZWANZIG Portal",
        timezone: "Europe/Berlin",
        country: None,
        region: None,
    },
    Portal {
        host: "portal.eenentwintig.net",
        locale: "nl",
        lang_country: "nl-NL",
        app_name: "EENENTWINTIG Portaal",
        timezone: "Europe/Amsterdam",
        country: None,
        region: None,
    },
    Portal {
        host: "portal.huszonegy.world",
        locale: "hu",
        lang_country: "hu-HU",
        app_name: "HUSZONEGY Portál",
        timezone: "Europe/Budapest",
        country: None,
        region: None,
    },
    Portal {
        host: "portal.dwadziesciajeden.pl",
        locale: "pl",
        lang_country: "pl-PL",
        app_name: "DWADZIEŚCIA JEDEN Portal",
        timezone: "Europe/Warsaw",
        country: None,
        region: None,
    },
    Portal {
        host: "portal.bitcoindiana.org",
        locale: "en",
        lang_country: "en-US",
        app_name: "Bitcoin Indiana",
        timezone: "America/Indiana/Indianapolis",
        country: Some("us"),
        region: Some("in"),
    },
    Portal {
        host: "pl.localhost",
        locale: "pl",
        lang_country: "pl-PL",
        app_name: "DWADZIEŚCIA JEDEN Portal",
        timezone: "Europe/Warsaw",
        country: None,
        region: None,
    },
    Portal {
        host: "hu.localhost",
        locale: "hu",
        lang_country: "hu-HU",
        app_name: "HUSZONEGY Portál",
        timezone: "Europe/Budapest",
        country: None,
        region: None,
    },
];

/// stefro/laravel-lang-country's `allowed` list in the PHP app's `config/lang-country.php`.
const ALLOWED_LANG_COUNTRIES: [&str; 33] = [
    "bn-BD", "bg-BG", "ca-ES", "cs-CZ", "da-DA", "de-AT", "de-CH", "de-DE", "en-AU", "en-CA", "en-CH", "en-GB",
    "en-US", "el-GR", "es-CL", "es-CO", "es-ES", "fr-BE", "fr-CA", "fr-CH", "fr-FR", "hu-HU", "id-ID", "it-CH",
    "it-IT", "lt-LT", "lv-LV", "nl-BE", "nl-NL", "ps-AF", "pt-PT", "pl-PL", "ru-RU",
];

impl Domain {
    /// The portal of the current web request, or the German portal outside one.
    pub fn current() -> Self {
        laravel::context::get_hidden(CONTEXT_KEY).unwrap_or_else(|| Self::for_host(FALLBACK_HOST))
    }

    pub(crate) fn remember(&self) {
        laravel::context::add_hidden(CONTEXT_KEY, self);
    }

    /// The portal served under `host`, or the German portal for any other host.
    pub fn for_host(host: &str) -> Self {
        let portal = PORTALS
            .iter()
            .find(|portal| portal.host == host)
            .or_else(|| PORTALS.iter().find(|portal| portal.host == FALLBACK_HOST))
            .expect("the fallback host is in the table");

        Self {
            locale: portal.locale.to_owned(),
            lang_country: portal.lang_country.to_owned(),
            app_name: portal.app_name.to_owned(),
            timezone: portal.timezone.to_owned(),
            country: portal.country.unwrap_or(portal.locale).to_owned(),
            region: portal.region.map(str::to_owned),
        }
    }
}

/// Whether `host` is one the portals are served under, from the `DomainMiddleware` table above.
pub fn is_portal_host(host: &str) -> bool {
    PORTALS.iter().any(|portal| portal.host == host)
}

/// Whether `lang_country` is in the package's `allowed` list, as `LangCountrySwitchController`
/// checks it.
pub fn is_allowed_lang_country(lang_country: &str) -> bool {
    ALLOWED_LANG_COUNTRIES.contains(&lang_country)
}

/// lang-country's `fallback`, which `PreferredLanguage` takes when nothing in the allowed list matches.
const FALLBACK_LANG_COUNTRY: &str = "en-GB";

/// lang-country's `setAllSessions`: what `PreferredLanguage` makes of `preferred` becomes the
/// session's `lang_country`, and its language the `locale`. `getLocale` looks for
/// `lang<xx-YY>.json` (no slash), which never exists, so the locale is always the two letters.
pub fn set_all_sessions(session: &Session, preferred: &str) {
    let lang_country = preferred_lang_country(Some(preferred)).unwrap_or(FALLBACK_LANG_COUNTRY);
    session.put("lang_country", lang_country);
    session.put("locale", &lang_country[..2]);
}

/// stefro/laravel-lang-country's `PreferredLanguage`: the most preferred `xx-YY` in the allowed
/// list, else the first allowed `lang_country` whose language matches a preferred bare `xx`.
pub fn preferred_lang_country(accept_language: Option<&str>) -> Option<&'static str> {
    let preferred = client_preferred_languages(accept_language.unwrap_or_default());

    preferred
        .iter()
        .filter(|lang| lang.len() == 5)
        .find_map(|lang| ALLOWED_LANG_COUNTRIES.iter().copied().find(|allowed| allowed == lang))
        .or_else(|| {
            preferred.iter().filter(|lang| lang.len() == 2).find_map(|lang| {
                ALLOWED_LANG_COUNTRIES
                    .iter()
                    .copied()
                    .find(|allowed| allowed.split('-').next() == Some(lang.as_str()))
            })
        })
}

/// The package's parse of `Accept-Language`, quirks included: a `q` that is neither `1` nor `0.x`
/// counts as 1, the country of a five-character tag is uppercased (the language keeps its case),
/// and ties in quality put the longer tag first, otherwise keeping the header's order.
fn client_preferred_languages(header: &str) -> Vec<String> {
    static PATTERN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)([a-z]{1,8}(-[a-z]{1,8})*)\s*(;\s*q\s*=\s*(1|0\.[0-9]+))?").expect("a valid pattern")
    });

    let mut ranked: Vec<(String, f64)> = Vec::new();
    for captures in PATTERN.captures_iter(header.trim()) {
        let mut lang = captures[1].to_owned();
        if let (5, Some((language, country))) = (lang.len(), lang.split_once('-')) {
            lang = format!("{language}-{}", country.to_uppercase());
        }
        let quality = captures.get(4).map_or(1.0, |q| q.as_str().parse().unwrap_or(1.0));

        // A repeated tag keeps its first position and takes the later quality, as a PHP array does.
        match ranked.iter_mut().find(|(seen, _)| *seen == lang) {
            Some(entry) => entry.1 = quality,
            None => ranked.push((lang, quality)),
        }
    }

    ranked.sort_by(|(a, qa), (b, qb)| qb.total_cmp(qa).then(b.len().cmp(&a.len())));
    ranked.into_iter().map(|(lang, _)| lang).collect()
}
