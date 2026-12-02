//! PHP semantics that data shared with the PHP app depends on byte for byte. The framework has no
//! PHP-compatible counterpart for any of them; each function names the PHP function it reproduces.

pub mod ascii;
pub mod json;

/// PHP's `trim($value)`, which strips only `" \t\n\r\0\x0B"`, not Unicode whitespace.
pub fn trim(value: &str) -> &str {
    value.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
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
