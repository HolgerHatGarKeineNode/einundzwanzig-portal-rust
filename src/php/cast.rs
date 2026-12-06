//! PHP's casts of a decoded JSON value. The PHP app casts the same value differently from place to
//! place (`(string)`, string interpolation, `$request->boolean()`, ...), and each caller reproduces
//! its place byte for byte, so the variants differ on purpose; the tests pin where.

use serde_json::Value;

/// A scalar the way PHP's string interpolation writes it; `None` for an array.
pub fn string(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(match number.as_f64() {
            Some(float) if !number.is_i64() && !number.is_u64() => float_string(float),
            _ => number.to_string(),
        }),
        Value::Bool(true) => Some("1".to_owned()),
        Value::Bool(false) | Value::Null => Some(String::new()),
        Value::Array(_) | Value::Object(_) => None,
    }
}

/// PHP's `(string)`, which writes an array as `Array`; a scalar as [`string`] writes it.
pub fn string_or_array(value: &Value) -> String {
    match value {
        Value::Array(_) | Value::Object(_) => "Array".to_owned(),
        scalar => string(scalar).unwrap_or_default(),
    }
}

/// PHP's `(string)` cast of a scalar. Unlike [`string`], `-0.0` keeps its sign, an integer beyond
/// `i64` goes through `f64`, and an array is blank.
pub fn scalar_string(value: &Value) -> String {
    match value {
        Value::Bool(true) => "1".to_owned(),
        Value::Bool(false) | Value::Null => String::new(),
        Value::Number(number) => match (number.as_i64(), number.as_f64()) {
            (Some(int), _) => int.to_string(),
            (None, Some(float)) if float.fract() == 0.0 && float.abs() < 1e15 => format!("{float:.0}"),
            (None, Some(float)) => float.to_string(),
            _ => number.to_string(),
        },
        Value::String(text) => text.clone(),
        Value::Array(_) | Value::Object(_) => String::new(),
    }
}

/// `(string) $scalar` of a decoded JSON or form value, a float in serde_json's form (`13.0`); an
/// array is blank.
pub fn display_string(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Bool(true) => "1".to_owned(),
        Value::Number(number) => number.to_string(),
        _ => String::new(),
    }
}

/// [`display_string`], but an array as its JSON text.
pub fn json_string(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Bool(true) => "1".to_owned(),
        Value::Bool(false) | Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// PHP's `(string)` for the shapes it reproduces exactly; a float or an array is refused with the
/// name of its kind.
pub fn exact_string(value: &Value) -> Result<String, &'static str> {
    match value {
        Value::Null | Value::Bool(false) => Ok(String::new()),
        Value::Bool(true) => Ok("1".to_owned()),
        Value::String(value) => Ok(value.clone()),
        Value::Number(number) if number.is_i64() || number.is_u64() => Ok(number.to_string()),
        Value::Number(_) => Err("float"),
        Value::Array(_) | Value::Object(_) => Err("array"),
    }
}

/// `(string) $float` under PHP 8: the shortest round-trip form, `1` for `1.0`.
fn float_string(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        value.to_string()
    }
}

/// PHP's `(int)` cast of a decoded JSON value.
pub fn int(value: &Value) -> i64 {
    match value {
        Value::Number(number) => number.as_i64().unwrap_or_else(|| {
            number
                .as_f64()
                .filter(|float| float.is_finite())
                .map_or(0, |float| float as i64)
        }),
        Value::String(text) => super::int_cast(text),
        Value::Bool(flag) => i64::from(*flag),
        Value::Array(list) => i64::from(!list.is_empty()),
        Value::Object(map) => i64::from(!map.is_empty()),
        Value::Null => 0,
    }
}

/// PHP's `(int)` of a value the app writes as an integer: a float, an integer beyond `i64` and an
/// array read `0`.
pub fn int_ignoring_floats(value: &Value) -> i64 {
    match value {
        Value::Number(number) => number.as_i64().unwrap_or(0),
        Value::String(text) => super::int_cast(text),
        Value::Bool(true) => 1,
        _ => 0,
    }
}

/// PHP's `(int)` of the values a login event may carry: a numeric string as `is_numeric` reads it,
/// any other by its leading digits alone, without fraction or exponent; an array is `None`.
pub fn int_leading_digits(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64().or_else(|| number.as_f64().map(|float| float as i64)),
        Value::String(text) => Some(super::int(text.trim_start()).unwrap_or_else(|| leading_int(text))),
        Value::Bool(flag) => Some(i64::from(*flag)),
        Value::Null => Some(0),
        _ => None,
    }
}

/// `(int) "12abc"`: the leading integer of a non-numeric string, `0` without one.
fn leading_int(text: &str) -> i64 {
    let text = text.trim_start();
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    let end = digits
        .bytes()
        .position(|byte| !byte.is_ascii_digit())
        .unwrap_or(digits.len());
    let sign = if text.starts_with('-') { "-" } else { "" };

    format!("{sign}{}", &digits[..end]).parse().unwrap_or(0)
}

/// PHP's `(bool)`.
pub fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        Value::String(text) => !text.is_empty() && text != "0",
        Value::Array(list) => !list.is_empty(),
        Value::Object(map) => !map.is_empty(),
    }
}

/// `$request->boolean()`: PHP's `FILTER_VALIDATE_BOOLEAN`.
pub fn boolean(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_i64() == Some(1),
        Some(Value::String(text)) => matches!(text.to_lowercase().as_str(), "1" | "true" | "on" | "yes"),
        _ => false,
    }
}

/// A form's on/off field: [`truthy`], except that the string `"false"` and any array are false.
pub fn form_flag(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::String(text)) => !matches!(text.as_str(), "" | "0" | "false"),
        Some(Value::Number(number)) => number.as_f64().is_some_and(|number| number != 0.0),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    fn decode(json: &str) -> Value {
        serde_json::from_str(json).unwrap()
    }

    /// What each string variant returned when the copies were gathered here; this is the ported
    /// behaviour, not PHP's output: string, string_or_array, scalar_string, display_string,
    /// json_string, exact_string. A number keeps its decoded text (`decoded_numbers_keep_their_text`).
    #[allow(clippy::type_complexity)]
    const STRINGS: &[(&str, Option<&str>, &str, &str, &str, &str, Result<&str, &str>)] = &[
        ("null", Some(""), "", "", "", "", Ok("")),
        ("true", Some("1"), "1", "1", "1", "1", Ok("1")),
        ("false", Some(""), "", "", "", "", Ok("")),
        ("0", Some("0"), "0", "0", "0", "0", Ok("0")),
        ("1", Some("1"), "1", "1", "1", "1", Ok("1")),
        ("-7", Some("-7"), "-7", "-7", "-7", "-7", Ok("-7")),
        (
            "9223372036854775807",
            Some("9223372036854775807"),
            "9223372036854775807",
            "9223372036854775807",
            "9223372036854775807",
            "9223372036854775807",
            Ok("9223372036854775807"),
        ),
        (
            "18446744073709551615",
            Some("18446744073709551615"),
            "18446744073709551615",
            "18446744073709552000",
            "18446744073709551615",
            "18446744073709551615",
            Ok("18446744073709551615"),
        ),
        ("0.0", Some("0"), "0", "0", "0.0", "0.0", Err("float")),
        ("-0.0", Some("0"), "0", "-0", "-0.0", "-0.0", Err("float")),
        ("1.0", Some("1"), "1", "1", "1.0", "1.0", Err("float")),
        ("13.0", Some("13"), "13", "13", "13.0", "13.0", Err("float")),
        ("13.5", Some("13.5"), "13.5", "13.5", "13.5", "13.5", Err("float")),
        ("0.1", Some("0.1"), "0.1", "0.1", "0.1", "0.1", Err("float")),
        ("-2.5", Some("-2.5"), "-2.5", "-2.5", "-2.5", "-2.5", Err("float")),
        (
            "1e15",
            Some("1000000000000000"),
            "1000000000000000",
            "1000000000000000",
            "1e+15",
            "1e+15",
            Err("float"),
        ),
        (
            "1e20",
            Some("100000000000000000000"),
            "100000000000000000000",
            "100000000000000000000",
            "1e+20",
            "1e+20",
            Err("float"),
        ),
        (
            "1.5e-7",
            Some("0.00000015"),
            "0.00000015",
            "0.00000015",
            "1.5e-7",
            "1.5e-7",
            Err("float"),
        ),
        ("1E2", Some("100"), "100", "100", "1e+2", "1e+2", Err("float")),
        ("-0", Some("-0"), "-0", "0", "-0", "-0", Ok("-0")),
        (
            "99999999999999999999",
            Some("100000000000000000000"),
            "100000000000000000000",
            "100000000000000000000",
            "99999999999999999999",
            "99999999999999999999",
            Err("float"),
        ),
        (
            "1e999",
            Some("1e+999"),
            "1e+999",
            "1e+999",
            "1e+999",
            "1e+999",
            Err("float"),
        ),
        (
            "-1e999",
            Some("-1e+999"),
            "-1e+999",
            "-1e+999",
            "-1e+999",
            "-1e+999",
            Err("float"),
        ),
        (r#""""#, Some(""), "", "", "", "", Ok("")),
        (r#""0""#, Some("0"), "0", "0", "0", "0", Ok("0")),
        (r#""abc""#, Some("abc"), "abc", "abc", "abc", "abc", Ok("abc")),
        (r#"" 1.0""#, Some(" 1.0"), " 1.0", " 1.0", " 1.0", " 1.0", Ok(" 1.0")),
        ("[]", None, "Array", "", "", "[]", Err("array")),
        ("[1]", None, "Array", "", "", "[1]", Err("array")),
        ("{}", None, "Array", "", "", "{}", Err("array")),
        (r#"{"a":1}"#, None, "Array", "", "", r#"{"a":1}"#, Err("array")),
    ];

    #[test]
    fn string_variants_keep_their_outputs() {
        for &(json, interpolated, or_array, scalar, display, json_text, exact) in STRINGS {
            let value = decode(json);

            assert_eq!(string(&value).as_deref(), interpolated, "string({json})");
            assert_eq!(string_or_array(&value), or_array, "string_or_array({json})");
            assert_eq!(scalar_string(&value), scalar, "scalar_string({json})");
            assert_eq!(display_string(&value), display, "display_string({json})");
            assert_eq!(json_string(&value), json_text, "json_string({json})");
            assert_eq!(
                exact_string(&value).as_deref().map_err(|kind| *kind),
                exact,
                "exact_string({json})"
            );
        }
    }

    /// What each int variant returned when the copies were gathered here: int, int_ignoring_floats,
    /// int_leading_digits.
    const INTS: &[(&str, i64, i64, Option<i64>)] = &[
        ("null", 0, 0, Some(0)),
        ("true", 1, 1, Some(1)),
        ("false", 0, 0, Some(0)),
        ("42", 42, 42, Some(42)),
        ("-7", -7, -7, Some(-7)),
        ("9223372036854775807", i64::MAX, i64::MAX, Some(i64::MAX)),
        ("18446744073709551615", i64::MAX, 0, Some(i64::MAX)),
        ("-0.0", 0, 0, Some(0)),
        ("13.0", 13, 0, Some(13)),
        ("13.5", 13, 0, Some(13)),
        ("-2.5", -2, 0, Some(-2)),
        ("1e20", i64::MAX, 0, Some(i64::MAX)),
        ("-0", 0, 0, Some(0)),
        ("99999999999999999999", i64::MAX, 0, Some(i64::MAX)),
        ("1e999", 0, 0, None),
        (r#""""#, 0, 0, Some(0)),
        (r#""0""#, 0, 0, Some(0)),
        (r#""12""#, 12, 12, Some(12)),
        (r#""abc""#, 0, 0, Some(0)),
        (r#""12abc""#, 12, 12, Some(12)),
        (r#"" 12""#, 12, 12, Some(12)),
        (r#""\u00a012""#, 0, 0, Some(12)),
        (r#""3.9""#, 3, 3, Some(3)),
        (r#""1e3""#, 1000, 1000, Some(1000)),
        (r#""1e3x""#, 1000, 1000, Some(1)),
        (r#""1e999""#, 0, 0, Some(1)),
        (r#""NaN""#, 0, 0, Some(0)),
        (r#""-5x""#, -5, -5, Some(-5)),
        ("[]", 0, 0, None),
        ("[1]", 1, 0, None),
        ("{}", 0, 0, None),
        (r#"{"a":1}"#, 1, 0, None),
    ];

    #[test]
    fn int_variants_keep_their_outputs() {
        for &(json, cast, ignoring_floats, leading_digits) in INTS {
            let value = decode(json);

            assert_eq!(int(&value), cast, "int({json})");
            assert_eq!(
                int_ignoring_floats(&value),
                ignoring_floats,
                "int_ignoring_floats({json})"
            );
            assert_eq!(int_leading_digits(&value), leading_digits, "int_leading_digits({json})");
        }
    }

    /// What each bool variant returned when the copies were gathered here: truthy, boolean,
    /// form_flag.
    const BOOLS: &[(&str, bool, bool, bool)] = &[
        ("null", false, false, false),
        ("true", true, true, true),
        ("false", false, false, false),
        ("0", false, false, false),
        ("1", true, true, true),
        ("2", true, false, true),
        ("-1", true, false, true),
        ("18446744073709551615", true, false, true),
        ("0.0", false, false, false),
        ("-0.0", false, false, false),
        ("1.0", true, false, true),
        ("0.1", true, false, true),
        ("1e-400", false, false, false),
        ("99999999999999999999", true, false, true),
        ("1e999", false, false, false),
        (r#""""#, false, false, false),
        (r#""0""#, false, false, false),
        (r#""1""#, true, true, true),
        (r#""0.0""#, true, false, true),
        (r#""false""#, true, false, false),
        (r#""true""#, true, true, true),
        (r#""TRUE""#, true, true, true),
        (r#""on""#, true, true, true),
        (r#""Yes""#, true, true, true),
        (r#""off""#, true, false, true),
        (r#"" 1""#, true, false, true),
        ("[]", false, false, false),
        ("[0]", true, false, false),
        ("{}", false, false, false),
        (r#"{"a":1}"#, true, false, false),
    ];

    #[test]
    fn bool_variants_keep_their_outputs() {
        for &(json, cast, filtered, flag) in BOOLS {
            let value = decode(json);

            assert_eq!(truthy(&value), cast, "truthy({json})");
            assert_eq!(boolean(Some(&value)), filtered, "boolean({json})");
            assert_eq!(form_flag(Some(&value)), flag, "form_flag({json})");
        }
        assert!(!boolean(None));
        assert!(!form_flag(None));
    }

    /// NaN has no JSON number. `1e999` does decode: laravel-rust turns on serde_json's
    /// `arbitrary_precision`, so a number keeps its text (exponent as `e+`), and one beyond `f64`
    /// has no `f64` value at all, which the tables above pin.
    #[test]
    fn decoded_numbers_keep_their_text() {
        assert_eq!(Value::from(f64::NAN), Value::Null);
        assert_eq!(decode("1e999").as_f64(), None);
        assert_eq!(decode("1E5").to_string(), "1e+5");
    }
}
