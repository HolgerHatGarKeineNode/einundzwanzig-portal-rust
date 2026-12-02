//! PHP semantics that data shared with the PHP app depends on byte for byte. The framework has no
//! PHP-compatible counterpart for any of them; each function names the PHP function it reproduces.

pub mod ascii;
pub mod date;
pub mod filter;
pub mod json;

use serde_json::Value;

/// PHP's `trim($value)`, which strips only `" \t\n\r\0\x0B"`, not Unicode whitespace.
pub fn trim(value: &str) -> &str {
    value.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
}

/// `(string) $request->query(..)`: a missing value reads empty, an array `Array`.
pub fn query_string(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(_) | Value::Object(_)) => "Array".to_owned(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

/// `htmlspecialchars($value, ENT_QUOTES)`, which Blade's `{{ }}` applies.
pub fn htmlspecialchars(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#039;")
}

/// A nullable string if PHP considers it truthy: set, not empty and not `"0"`.
pub fn truthy(value: Option<&str>) -> Option<&str> {
    value.filter(|value| !value.is_empty() && *value != "0")
}

/// `(int) $value` for the strings PHP's `is_numeric` accepts; anything else is `None`.
pub fn int(value: &str) -> Option<i64> {
    value.parse::<i64>().ok().or_else(|| {
        value
            .parse::<f64>()
            .ok()
            .filter(|number| number.is_finite())
            .map(|number| number as i64)
    })
}

/// `(float) $value` for the strings PHP's `is_numeric` accepts; anything else is `None`.
pub fn numeric(value: &str) -> Option<f64> {
    value.parse::<f64>().ok().filter(|number| number.is_finite())
}

/// `FiltersNumericIds::numericIds`: the values of a query field that PHP's `is_numeric` accepts,
/// cast with `(int)`. A single value counts as a list of one.
pub fn numeric_ids(selected: Option<&Value>) -> Vec<i64> {
    let values: Vec<&Value> = match selected {
        None => Vec::new(),
        Some(Value::Array(values)) => values.iter().collect(),
        Some(Value::Object(values)) => values.values().collect(),
        Some(value) => vec![value],
    };

    values.into_iter().filter_map(Value::as_str).filter_map(int).collect()
}

/// PHP's `rawurlencode`: like [`urlencode`], but a space is `%20` and `~` stays as it is.
pub fn rawurlencode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// A route parameter as Laravel's `UrlGenerator` puts it in a path: [`rawurlencode`], with the
/// characters of its `$dontEncode` list put back.
pub fn route_parameter(value: &str) -> String {
    const KEPT: [(&str, &str); 14] = [
        ("%2F", "/"),
        ("%40", "@"),
        ("%3A", ":"),
        ("%3B", ";"),
        ("%2C", ","),
        ("%3D", "="),
        ("%2B", "+"),
        ("%21", "!"),
        ("%2A", "*"),
        ("%7C", "|"),
        ("%3F", "?"),
        ("%26", "&"),
        ("%23", "#"),
        ("%25", "%"),
    ];

    KEPT.iter()
        .fold(rawurlencode(value), |path, (encoded, kept)| path.replace(encoded, kept))
}

/// PHP's `urlencode`: spaces become `+`, everything but letters, digits and `-_.` is %-encoded.
pub fn urlencode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (byte as char).to_string(),
            b' ' => "+".to_owned(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}
