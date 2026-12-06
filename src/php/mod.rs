//! PHP semantics that data shared with the PHP app depends on byte for byte. The framework has no
//! PHP-compatible counterpart for any of them; each function names the PHP function it reproduces.

pub mod ascii;
pub mod cast;
pub mod date;
pub mod filter;
pub mod json;
pub mod query;
pub mod slug;
pub mod validate;

use serde_json::Value;

/// PHP's `trim($value)`, which strips only `" \t\n\r\0\x0B"`, not Unicode whitespace.
pub fn trim(value: &str) -> &str {
    value.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
}

/// Laravel's `Str::trim`, which `TrimStrings` applies: PHP's `trim` characters, PCRE's Unicode
/// `\s` and `Str::INVISIBLE_CHARACTERS`. The set was read off the PHP app's vendor code point by
/// code point.
pub fn str_trim(value: &str) -> &str {
    value.trim_matches(|c: char| {
        matches!(
            c,
            '\0' | '\t'..='\r'
                | ' '
                | '\u{85}'
                | '\u{A0}'
                | '\u{AD}'
                | '\u{34F}'
                | '\u{61C}'
                | '\u{115F}'
                | '\u{1160}'
                | '\u{1680}'
                | '\u{17B4}'
                | '\u{17B5}'
                | '\u{180E}'
                | '\u{2000}'..='\u{200F}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'..='\u{2065}'
                | '\u{206A}'..='\u{206F}'
                | '\u{2800}'
                | '\u{3000}'
                | '\u{3164}'
                | '\u{FEFF}'
                | '\u{FFA0}'
                | '\u{1D159}'
                | '\u{1D173}'..='\u{1D17A}'
                | '\u{E0020}'
        )
    })
}

/// The PHP app's `TextNormalizer::label`: `trim(preg_replace('/[^\S\r\n]+/u', ' ', $value))`, each
/// run of whitespace other than line breaks as one space, after `without_line_separators`. Stored
/// labels are squished natively (owner decision B1, P9 WP4); only a new slug is still made from
/// this form of the name, so it stays the slug the PHP app made.
pub fn label(value: &str) -> String {
    let mut collapsed = String::with_capacity(value.len());
    let mut in_run = false;
    for c in without_line_separators(value).chars() {
        if c.is_whitespace() && c != '\r' && c != '\n' {
            if !in_run {
                collapsed.push(' ');
            }
            in_run = true;
        } else {
            collapsed.push(c);
            in_run = false;
        }
    }

    trim(&collapsed).to_owned()
}

/// The PHP app's `TextNormalizer::prose` of a nullable field: line separators as newlines, trimmed,
/// and nothing left is `null`.
pub fn prose(text: Option<String>) -> Option<String> {
    text.map(|text| trim(&without_line_separators(&text)).to_owned())
        .filter(|text| !text.is_empty())
}

/// `TextNormalizer::withoutLineSeparators`: U+2028 and U+2029 as a plain newline. swentel signs
/// an event holding either with an id that is not NIP-01's, and relays refuse it.
pub fn without_line_separators(value: &str) -> String {
    value.replace(['\u{2028}', '\u{2029}'], "\n")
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

/// PHP's `(int)` cast of any string: its leading number after whitespace, `0` without one, so
/// `"10x"` is 10. A finite number beyond the integer range saturates; an infinite one is `0`.
pub fn int_cast(value: &str) -> i64 {
    let number = leading_number(value);
    number.parse::<i64>().unwrap_or_else(|_| {
        let number = number.parse::<f64>().unwrap_or(0.0);
        if number.is_finite() { number as i64 } else { 0 }
    })
}

/// PHP's `(float)` cast of any string: its leading number after whitespace, `0.0` without one.
pub fn float_cast(value: &str) -> f64 {
    leading_number(value).parse().unwrap_or(0.0)
}

/// The numeric prefix PHP's string casts read: a sign, digits with an optional fraction, and an
/// exponent only when digits follow it.
fn leading_number(value: &str) -> &str {
    let text = value.trim_start_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);
    let bytes = text.as_bytes();
    let digits_from = |start: usize| start + bytes[start..].iter().take_while(|byte| byte.is_ascii_digit()).count();

    let start = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let mut end = digits_from(start);
    let mut mantissa = end - start;
    if bytes.get(end) == Some(&b'.') {
        let fraction_end = digits_from(end + 1);
        mantissa += fraction_end - end - 1;
        end = fraction_end;
    }
    if mantissa == 0 {
        return "";
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
        let exponent_end = digits_from(end + 1 + sign);
        if exponent_end > end + 1 + sign {
            end = exponent_end;
        }
    }

    &text[..end]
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
    rawurlencode_bytes(value.as_bytes())
}

/// [`rawurlencode`] of bytes that need not be UTF-8.
pub fn rawurlencode_bytes(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// A route parameter as Laravel's `RouteUrlGenerator` puts it in a path: `encodeParameter`
/// (`%`, `?` and `#` escaped first), then [`rawurlencode`] with the characters of its
/// `$dontEncode` list put back by one `strtr` pass.
pub fn route_parameter(value: &str) -> String {
    const KEPT: [(&str, char); 14] = [
        ("%2F", '/'),
        ("%40", '@'),
        ("%3A", ':'),
        ("%3B", ';'),
        ("%2C", ','),
        ("%3D", '='),
        ("%2B", '+'),
        ("%21", '!'),
        ("%2A", '*'),
        ("%7C", '|'),
        ("%3F", '?'),
        ("%26", '&'),
        ("%23", '#'),
        ("%25", '%'),
    ];

    let escaped = value.replace('%', "%25").replace('?', "%3F").replace('#', "%23");
    let encoded = rawurlencode(&escaped);
    let mut path = String::with_capacity(encoded.len());
    let mut rest = encoded.as_str();
    // `rawurlencode` output is literal bytes and `%XX` triplets, so a triplet-wise lookup is `strtr`...
    while let Some(at) = rest.find('%') {
        path.push_str(&rest[..at]);
        let triplet = &rest[at..at + 3];
        match KEPT.iter().find(|(encoded, _)| *encoded == triplet) {
            Some((_, kept)) => path.push(*kept),
            None => path.push_str(triplet),
        }
        rest = &rest[at + 3..];
    }
    path.push_str(rest);

    path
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

#[cfg(test)]
mod tests {
    use super::{float_cast, int_cast, str_trim};

    /// Every code point `Str::trim` strips, printed by the PHP app's vendor for each of U+0000 to
    /// U+10FFFF.
    const STR_TRIM_SET: &str = "0000 0009 000A 000B 000C 000D 0020 0085 00A0 00AD 034F 061C 115F 1160 1680 17B4 \
        17B5 180E 2000 2001 2002 2003 2004 2005 2006 2007 2008 2009 200A 200B 200C 200D 200E 200F 2028 2029 202F \
        205F 2060 2061 2062 2063 2064 2065 206A 206B 206C 206D 206E 206F 2800 3000 3164 FEFF FFA0 1D159 1D173 \
        1D174 1D175 1D176 1D177 1D178 1D179 1D17A E0020";

    #[test]
    fn str_trim_strips_exactly_the_characters_laravel_strips() {
        let expected: Vec<u32> = STR_TRIM_SET
            .split_whitespace()
            .map(|hex| u32::from_str_radix(hex, 16).unwrap())
            .collect();
        let stripped: Vec<u32> = (0..=0x10FFFF)
            .filter_map(char::from_u32)
            .filter(|c| str_trim(c.encode_utf8(&mut [0; 4])).is_empty())
            .map(u32::from)
            .collect();

        assert_eq!(stripped, expected);
        assert_eq!(str_trim("\u{A0} cz\u{200B}\u{FEFF}"), "cz");
        assert_eq!(str_trim("a\u{A0}b"), "a\u{A0}b");
    }

    /// `(int) $s` and `(float) $s`, printed by PHP 8.5 for each input.
    const CASTS: &[(&str, i64, f64)] = &[
        ("10", 10, 10.0),
        ("10x", 10, 10.0),
        (" 10", 10, 10.0),
        ("10 ", 10, 10.0),
        ("+5", 5, 5.0),
        ("-7abc", -7, -7.0),
        ("3.9", 3, 3.9),
        ("-3.9", -3, -3.9),
        (".5", 0, 0.5),
        ("5.", 5, 5.0),
        ("1e3", 1000, 1000.0),
        ("1e3x", 1000, 1000.0),
        ("1e", 1, 1.0),
        ("2.5s", 2, 2.5),
        ("0x1A", 0, 0.0),
        ("abc", 0, 0.0),
        ("", 0, 0.0),
        ("-", 0, 0.0),
        ("  \t\n12", 12, 12.0),
        ("9999999999999999999", i64::MAX, 1.0e19),
        ("-9999999999999999999", i64::MIN, -1.0e19),
        ("1e19", i64::MAX, 1.0e19),
        ("1e999", 0, f64::INFINITY),
        ("-.5e1", -5, -5.0),
        (".", 0, 0.0),
        ("e5", 0, 0.0),
        ("07", 7, 7.0),
    ];

    #[test]
    fn strings_cast_like_php() {
        for &(input, int, float) in CASTS {
            assert_eq!(int_cast(input), int, "(int) {input:?}");
            assert_eq!(float_cast(input), float, "(float) {input:?}");
        }
    }
}
