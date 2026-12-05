//! Compares a rendered page's props with the shape of design-lead's fixture for that page, the
//! handler contract in `resources/js/types/pages/` made concrete: the same keys at every level and
//! the same JSON type wherever both sides carry a value.

#![allow(dead_code)]

use laravel::Application;
use laravel::inertia::AssertablePage;
use serde_json::{Map, Value};

/// The app with a fixed URL, so the absolute URLs in props don't depend on a local `.env`.
pub fn app() -> Application {
    app::testing::configure()
        .with_env("APP_URL", "http://portal.test")
        .create()
}

/// Maps keyed by data, such as region codes, whose keys differ from the fixture's by nature.
const DATA_KEYED: [&str; 2] = ["urls", "countryUrls"];

/// The keys every page shares through `HandleInertiaRequests`.
pub const SHARED: [&str; 13] = [
    "appName",
    "status",
    "auth",
    "country",
    "locale",
    "langCountry",
    "languageOptions",
    "countryOptions",
    "countrySwitchUrl",
    "loginUrl",
    "meetupPrivacyHint",
    "ledMeetups",
    "translations",
];

/// The keys `HandleInertiaRequests` shares with signed-in users only.
const MEMBER_SHARED: [&str; 2] = ["userTimezone", "timezoneOptions"];

/// What the framework adds to every page: validation errors and the native head tags.
const FRAMEWORK: [&str; 2] = ["errors", "head"];

/// Asserts the page's own props against `resources/js/dev/fixtures/<fixture>.json`.
#[track_caller]
pub fn assert_matches_fixture(page: &AssertablePage, fixture: &str) {
    let path = format!(
        "{}/resources/js/dev/fixtures/{fixture}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let contract: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("fixture")).expect("fixture JSON");
    let props = &page.page().props;

    let is_own = |key: &str| !FRAMEWORK.contains(&key) && !SHARED.contains(&key) && !MEMBER_SHARED.contains(&key);
    let own: Map<String, Value> = props
        .iter()
        .filter(|(key, _)| is_own(key))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    let mut mismatches = Vec::new();
    compare("", &Value::Object(own), &contract["props"], &mut mismatches);
    for key in SHARED {
        if !props.contains_key(key) {
            mismatches.push(format!("shared prop `{key}` is missing"));
        }
    }

    assert!(
        mismatches.is_empty(),
        "{fixture} shape mismatches:\n{}",
        mismatches.join("\n")
    );
}

fn compare(path: &str, actual: &Value, expected: &Value, mismatches: &mut Vec<String>) {
    match (actual, expected) {
        (Value::Null, _) | (_, Value::Null) => {}
        (Value::Object(actual), Value::Object(expected)) => {
            let key = path.rsplit('.').next().unwrap_or(path);
            // One arm of a tagged union only matches the fixture's arm with the same tag.
            if actual
                .get("state")
                .is_some_and(|state| Some(state) != expected.get("state"))
            {
                return;
            }
            if DATA_KEYED.contains(&key) {
                return;
            }
            for name in expected.keys() {
                if !actual.contains_key(name) {
                    mismatches.push(format!("{path}.{name}: missing"));
                }
            }
            for (name, value) in actual {
                match expected.get(name) {
                    Some(expected) => compare(&format!("{path}.{name}"), value, expected, mismatches),
                    // Laravel's paginator links carry the page number too.
                    None if name == "page" && path.ends_with("links[]") => {}
                    None => mismatches.push(format!("{path}.{name}: not in the contract")),
                }
            }
        }
        (Value::Array(actual), Value::Array(expected)) => {
            if let Some(expected) = expected.first() {
                for item in actual {
                    compare(&format!("{path}[]"), item, expected, mismatches);
                }
            }
        }
        (Value::Bool(_), Value::Bool(_))
        | (Value::Number(_), Value::Number(_))
        | (Value::String(_), Value::String(_)) => {}
        _ => mismatches.push(format!("{path}: {actual} has another type than {expected}")),
    }
}
