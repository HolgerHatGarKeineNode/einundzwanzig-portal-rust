/// One entry of the PHP app's `lang-country.languages`.
pub struct Language {
    pub code: &'static str,
    pub name: &'static str,
    /// The `xx-YY` variants the language selector offers, in its order.
    pub countries: &'static [&'static str],
    /// The calendar's title in this language.
    pub calendar_name: &'static str,
}

/// `config('lang-country.languages')`: every language has a `lang/<code>.json`, so the selector
/// offers all of them.
pub const LANGUAGES: [Language; 9] = [
    language("cs", "Čeština", &["cs-CZ"], "Jednadvacet"),
    language("de", "Deutsch", &["de-DE", "de-AT", "de-CH"], "Einundzwanzig"),
    language("en", "English", &["en-GB", "en-US", "en-AU", "en-CA"], "Twenty-one"),
    language("es", "Español", &["es-ES", "es-CL", "es-CO"], "Veintiuno"),
    language("hu", "Magyar", &["hu-HU"], "Huszonegy"),
    language("lv", "Latviešu", &["lv-LV"], "Divdesmit viens"),
    language("nl", "Nederlands", &["nl-NL", "nl-BE"], "Eenentwintig"),
    language("pl", "Polski", &["pl-PL"], "Dwadzieścia jeden"),
    language("pt", "Português", &["pt-PT"], "Vinte e um"),
];

/// `lang-country.fallback`, for a session without a `lang_country`.
pub const FALLBACK_LANG_COUNTRY: &str = "en-GB";

const fn language(
    code: &'static str,
    name: &'static str,
    countries: &'static [&'static str],
    calendar_name: &'static str,
) -> Language {
    Language {
        code,
        name,
        countries,
        calendar_name,
    }
}

pub fn find(code: &str) -> Option<&'static Language> {
    LANGUAGES.iter().find(|language| language.code == code)
}
