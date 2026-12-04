//! PHP's `json_encode`, where its output differs from `serde_json`'s.

use std::io::{self, Write};

use serde::Serialize;
use serde_json::Value;
use serde_json::ser::{Formatter, Serializer};

/// `json_encode($value, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE)`.
pub fn encode(value: &impl Serialize) -> String {
    let mut json = Vec::new();
    value
        .serialize(&mut Serializer::with_formatter(&mut json, PhpFormatter))
        .expect("serializing into memory cannot fail");

    String::from_utf8(json).expect("serde_json writes UTF-8")
}

/// `json_encode($value)` with the default flags: `/` and every non-ASCII character escaped.
pub fn encode_escaped(value: &Value) -> String {
    let mut escaped = String::new();
    for character in serde_json::to_string(&round_trip(value)).unwrap_or_default().chars() {
        match character {
            '/' => escaped.push_str("\\/"),
            character if character.is_ascii() => escaped.push(character),
            character => {
                let mut units = [0u16; 2];
                for unit in character.encode_utf16(&mut units) {
                    escaped.push_str(&format!("\\u{unit:04x}"));
                }
            }
        }
    }

    escaped
}

/// A float the way `json_encode` writes it: without a fractional part it is an integer (`13`, not `13.0`).
pub fn float(value: f64) -> Value {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        Value::from(value as i64)
    } else {
        Value::from(value)
    }
}

/// A decoded JSON column re-encoded the way PHP's `json_decode` + `json_encode` round trip does.
pub fn round_trip(value: &Value) -> Value {
    match value {
        Value::Number(number) if number.is_f64() => number.as_f64().map_or(Value::Null, float),
        Value::Array(list) => list.iter().map(round_trip).collect(),
        Value::Object(map) => map
            .iter()
            .map(|(key, value)| (key.clone(), round_trip(value)))
            .collect(),
        other => other.clone(),
    }
}

/// A JSON column under Eloquent's `array` cast, re-encoded: `json_decode($json, true)` turns every
/// object into an array, so an empty object comes back as `[]` and `{"0": a, "1": b}` as a list.
pub fn array_cast(value: &Value) -> Value {
    match value {
        Value::Object(map) if map.keys().enumerate().all(|(index, key)| *key == index.to_string()) => {
            map.values().map(array_cast).collect()
        }
        Value::Object(map) => map
            .iter()
            .map(|(key, value)| (key.clone(), array_cast(value)))
            .collect(),
        Value::Array(list) => list.iter().map(array_cast).collect(),
        other => round_trip(other),
    }
}

/// `serde_json`'s compact output plus the one escape PHP keeps under `JSON_UNESCAPED_UNICODE`:
/// U+2028 and U+2029, unless `JSON_UNESCAPED_LINE_TERMINATORS` is set.
struct PhpFormatter;

impl Formatter for PhpFormatter {
    fn write_string_fragment<W: ?Sized + Write>(&mut self, writer: &mut W, fragment: &str) -> io::Result<()> {
        let bytes = fragment.as_bytes();
        let mut written = 0;
        for (index, separator) in fragment.match_indices(['\u{2028}', '\u{2029}']) {
            writer.write_all(&bytes[written..index])?;
            writer.write_all(if separator == "\u{2028}" {
                b"\\u2028"
            } else {
                b"\\u2029"
            })?;
            written = index + separator.len();
        }

        writer.write_all(&bytes[written..])
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn encode_escaped_matches_json_encode_defaults() {
        assert_eq!(
            encode_escaped(&json!({"a": "é/x", "n": 1.0})),
            r#"{"a":"\u00e9\/x","n":1}"#
        );
        assert_eq!(encode_escaped(&json!(["😀"])), r#"["\ud83d\ude00"]"#);
    }
}
