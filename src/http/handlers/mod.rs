pub mod cities;
pub mod meetups;
pub mod user;
pub mod welcome;

use laravel::prelude::*;

/// The query string's name/value pairs, before the input middleware trims or nulls anything.
pub fn query_pairs(request: &Request) -> Vec<(String, String)> {
    request
        .uri()
        .query()
        .and_then(|query| serde_urlencoded::from_str(query).ok())
        .unwrap_or_default()
}

/// PHP's `$request->has($name)` for the query string: a blank `name=` counts, and so does `name[]`.
pub fn has_query_param(request: &Request, name: &str) -> bool {
    query_pairs(request).iter().any(|(key, _)| is_param(key, name))
}

fn is_param(key: &str, name: &str) -> bool {
    key == name || key.strip_prefix(name).is_some_and(|rest| rest.starts_with('['))
}
