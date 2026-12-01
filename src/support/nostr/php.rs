//! The few PHP semantics the published payload depends on byte for byte.

use std::fmt::Write;

/// PHP's `trim($value)`, which strips only `" \t\n\r\0\x0B"`, not Unicode whitespace.
pub fn trim(value: &str) -> &str {
    value.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
}

/// A nullable string if PHP considers it truthy: set, not empty and not `"0"`.
pub fn truthy(value: Option<&str>) -> Option<&str> {
    value.filter(|value| !value.is_empty() && *value != "0")
}

/// A string as `json_encode(..., JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE)` writes it.
///
/// U+2028 and U+2029 stay escaped under those flags, which `serde_json` does not do...
pub fn push_json_string(json: &mut String, value: &str) {
    json.push('"');
    for char in value.chars() {
        match char {
            '"' => json.push_str("\\\""),
            '\\' => json.push_str("\\\\"),
            '\u{08}' => json.push_str("\\b"),
            '\u{0C}' => json.push_str("\\f"),
            '\n' => json.push_str("\\n"),
            '\r' => json.push_str("\\r"),
            '\t' => json.push_str("\\t"),
            '\u{00}'..='\u{1F}' | '\u{2028}' | '\u{2029}' => {
                write!(json, "\\u{:04x}", u32::from(char)).expect("writing to a String cannot fail");
            }
            _ => json.push(char),
        }
    }
    json.push('"');
}
