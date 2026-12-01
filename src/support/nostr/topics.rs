use std::sync::LazyLock;

use regex::Regex;

use super::calendar::City;
use super::php;
use crate::support::ascii;

const STATIC_TOPICS: [&str; 2] = ["bitcoin", "meetup"];

static SEPARATORS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[^\p{L}\p{N}\p{M}]+").expect("the topic separator pattern is valid"));

/// The `t` tags for a city: the static topics, then city, region, `<region>-<country>`, region code and country code.
///
/// Every part appears normalised and, when it differs, ASCII-folded; duplicates keep their first position...
pub fn topic_tags(city: &City) -> Vec<String> {
    let region_code = city.region.as_ref().and_then(|region| non_empty(&region.code));
    let country_code = non_empty(&city.country.code);
    let combined = region_code
        .zip(country_code)
        .map(|(region, country)| format!("{region}-{country}"));

    let sources = [
        Some(city.name.as_str()),
        city.region.as_ref().map(|region| region.name.as_str()),
        combined.as_deref(),
        region_code,
        country_code,
    ];

    let mut topics: Vec<String> = STATIC_TOPICS.map(str::to_owned).into();
    for topic in sources.into_iter().flatten().flat_map(variants) {
        if !topics.contains(&topic) {
            topics.push(topic);
        }
    }

    topics
}

fn variants(value: &str) -> Vec<String> {
    let native = normalise(value);
    if native.is_empty() {
        return Vec::new();
    }

    let folded = normalise(&ascii::fold(value));
    if folded.is_empty() || folded == native {
        vec![native]
    } else {
        vec![native, folded]
    }
}

fn normalise(value: &str) -> String {
    let lowered = php::trim(value).to_lowercase();

    SEPARATORS.replace_all(&lowered, "-").trim_matches('-').to_owned()
}

fn non_empty(value: &str) -> Option<&str> {
    let trimmed = php::trim(value);

    (!trimmed.is_empty()).then_some(trimmed)
}
