//! Laravel's validator as the PHP app's form requests run it on loosely typed input: PHP's notion
//! of an integer, a number, a date and a URL, its message for each rule, and the order in which it
//! reports them. The framework's typed validation reads `"12"` and `2030-05-14 19:00:00`
//! differently, and the write API answers with the PHP app's exact errors.

use std::sync::LazyLock;

use laravel::validation::InvalidInput;
use regex::Regex;
use serde_json::{Map, Value};

use crate::localization::trans_with;

/// One rule of a field, named as in a Laravel rules array.
#[derive(Clone, Copy)]
pub enum Rule<'r> {
    /// Skip the field's other rules when the request leaves it out.
    Sometimes,
    /// Skip the field's other rules when it is `null`.
    Nullable,
    Required,
    RequiredWith(&'r str),
    RequiredWithout(&'r str),
    String,
    Integer,
    Numeric,
    Boolean,
    Array,
    Url,
    /// `url:http,https`: a URL with one of the given schemes.
    UrlWith(&'r [&'r str]),
    /// `filter_var($value, FILTER_VALIDATE_IP)`: an IPv4 or IPv6 address.
    Ip,
    Date,
    DateFormat(&'r str),
    Min(i64),
    Max(i64),
    Between(i64, i64),
    Size(i64),
    /// Letters and combining marks only (`\pL\pM`).
    Alpha,
    In(&'r [&'r str]),
    After(&'r str),
    AfterOrEqual(&'r str),
    /// `before:<date>` against a literal date, the only form this app uses.
    Before(&'r str),
    /// The field, when filled, forbids the other fields being filled.
    Prohibits(&'r str),
}

impl Rule<'_> {
    fn implicit(self) -> bool {
        matches!(self, Rule::Required | Rule::RequiredWith(_) | Rule::RequiredWithout(_))
    }

    /// The rule's name in a custom message key such as `location.required_without`.
    fn name(self) -> &'static str {
        match self {
            Rule::Sometimes => "sometimes",
            Rule::Nullable => "nullable",
            Rule::Required => "required",
            Rule::RequiredWith(_) => "required_with",
            Rule::RequiredWithout(_) => "required_without",
            Rule::String => "string",
            Rule::Integer => "integer",
            Rule::Numeric => "numeric",
            Rule::Boolean => "boolean",
            Rule::Array => "array",
            Rule::Url | Rule::UrlWith(_) => "url",
            Rule::Ip => "ip",
            Rule::Date => "date",
            Rule::DateFormat(_) => "date_format",
            Rule::Min(_) => "min",
            Rule::Max(_) => "max",
            Rule::Between(..) => "between",
            Rule::Size(_) => "size",
            Rule::Alpha => "alpha",
            Rule::In(_) => "in",
            Rule::After(_) => "after",
            Rule::AfterOrEqual(_) => "after_or_equal",
            Rule::Before(_) => "before",
            Rule::Prohibits(_) => "prohibits",
        }
    }
}

/// A failed rule: the message key, another field the message names, and literal replacements.
type Failure<'r> = (String, Option<(&'r str, &'r str)>, Vec<(&'r str, String)>);

/// The input of one request and the errors found in it, in the order Laravel reports them.
pub struct Validator<'a> {
    input: &'a Map<String, Value>,
    errors: InvalidInput,
    messages: Vec<(&'a str, String)>,
    attributes: Vec<(&'a str, String)>,
}

impl<'a> Validator<'a> {
    pub fn new(input: &'a Map<String, Value>) -> Self {
        Self {
            input,
            errors: InvalidInput::new(),
            messages: Vec::new(),
            attributes: Vec::new(),
        }
    }

    /// A custom message for one rule of one field, keyed as in a Laravel messages array
    /// (`location.required_without`).
    pub fn message(mut self, key: &'a str, message: String) -> Self {
        self.messages.push((key, message));
        self
    }

    /// A custom attribute name for one field, as the third argument of `$this->validate()`.
    pub fn attribute(mut self, field: &'a str, name: String) -> Self {
        self.attributes.push((field, name));
        self
    }

    /// The value at a dotted path such as `links.0.url`.
    pub fn get(&self, path: &str) -> Option<&'a Value> {
        path.split('.').try_fold(None::<&Value>, |value, segment| {
            let next = match value {
                None => self.input.get(segment),
                Some(Value::Object(map)) => map.get(segment),
                Some(Value::Array(list)) => segment.parse::<usize>().ok().and_then(|index| list.get(index)),
                Some(_) => None,
            };
            next.map(Some)
        })?
    }

    pub fn add(&mut self, field: impl Into<String>, message: impl Into<String>) {
        self.errors.add(field.into(), message.into());
    }

    /// Runs the rules of one field in order and records each failure. A failed `required` stops
    /// the field, as Laravel's `shouldStopValidating` does. Returns whether the field passed.
    pub async fn check(&mut self, field: &str, rules: &[Rule<'_>]) -> laravel::Result<bool> {
        let value = self.get(field);
        if rules.iter().any(|rule| matches!(rule, Rule::Sometimes)) && value.is_none() {
            return Ok(true);
        }
        let nullable = rules.iter().any(|rule| matches!(rule, Rule::Nullable));

        let mut passed = true;
        for rule in rules {
            if matches!(rule, Rule::Sometimes | Rule::Nullable) {
                continue;
            }
            // Laravel's `isValidatable`: an ordinary rule needs the field present and not blank
            // (`presentOrRuleIsImplicit`), and not null when it is nullable.
            if !rule.implicit() && (value.is_none() || blank(value) || (nullable && value.is_some_and(Value::is_null)))
            {
                continue;
            }
            if let Some(message) = self.failure(field, *rule, value, rules).await? {
                let key = format!("{field}.{}", rule.name());
                let message = match self.messages.iter().find(|(custom, _)| *custom == key) {
                    Some((_, custom)) => custom.clone(),
                    None => message,
                };
                self.errors.add(field.to_owned(), message);
                passed = false;
                if rule.implicit() {
                    break;
                }
            }
        }

        Ok(passed)
    }

    /// Every error so far as (field, message), in the order Laravel's message bag holds them.
    pub fn messages(&self) -> Vec<(String, String)> {
        let errors = serde_json::to_value(&self.errors).unwrap_or_default();
        let Value::Object(fields) = errors else {
            return Vec::new();
        };
        fields
            .into_iter()
            .flat_map(|(field, messages)| {
                let messages = match messages {
                    Value::Array(messages) => messages,
                    _ => Vec::new(),
                };
                messages
                    .into_iter()
                    .filter_map(|message| message.as_str().map(str::to_owned))
                    .map(move |message| (field.clone(), message))
            })
            .collect()
    }

    /// The errors as the `422` response, or nothing when the input passed.
    pub fn finish(self) -> laravel::Result<()> {
        if self.errors.is_empty() {
            Ok(())
        } else {
            Err(self.errors.into())
        }
    }

    async fn failure(
        &self,
        field: &str,
        rule: Rule<'_>,
        value: Option<&Value>,
        rules: &[Rule<'_>],
    ) -> laravel::Result<Option<String>> {
        let plain = |failed: bool, key: &str| failed.then(|| (key.to_owned(), None, Vec::new()));
        let size = || size(value, rules);
        let format = rules.iter().find_map(|rule| match rule {
            Rule::DateFormat(format) => Some(*format),
            _ => None,
        });

        let failed: Option<Failure> = match rule {
            Rule::Sometimes | Rule::Nullable => None,
            Rule::Required => plain(!filled(value), "validation.required"),
            Rule::RequiredWith(other) => (filled(self.get(other)) && !filled(value)).then(|| {
                (
                    "validation.required_with".to_owned(),
                    Some(("values", other)),
                    Vec::new(),
                )
            }),
            Rule::RequiredWithout(other) => (!filled(self.get(other)) && !filled(value)).then(|| {
                (
                    "validation.required_without".to_owned(),
                    Some(("values", other)),
                    Vec::new(),
                )
            }),
            Rule::String => plain(!value.is_some_and(Value::is_string), "validation.string"),
            Rule::Integer => plain(integer(value).is_none(), "validation.integer"),
            Rule::Numeric => plain(number(value).is_none(), "validation.numeric"),
            Rule::Boolean => plain(!boolean(value), "validation.boolean"),
            Rule::Array => plain(!value.is_some_and(Value::is_array), "validation.array"),
            Rule::Url => plain(!value.and_then(Value::as_str).is_some_and(is_url), "validation.url"),
            Rule::UrlWith(schemes) => plain(
                !value
                    .and_then(Value::as_str)
                    .is_some_and(|text| is_url_with(text, schemes)),
                "validation.url",
            ),
            Rule::Ip => plain(
                !value
                    .and_then(Value::as_str)
                    .is_some_and(|text| text.parse::<std::net::IpAddr>().is_ok()),
                "validation.ip",
            ),
            Rule::Date => plain(date(value).is_none(), "validation.date"),
            Rule::DateFormat(format) => (!value
                .and_then(Value::as_str)
                .is_some_and(|text| matches_format(text, format)))
            .then(|| {
                (
                    "validation.date_format".to_owned(),
                    None,
                    vec![("format", format.to_owned())],
                )
            }),
            Rule::Min(min) => {
                let (size, kind) = size();
                (size < min as f64).then(|| (format!("validation.min.{kind}"), None, vec![("min", min.to_string())]))
            }
            Rule::Max(max) => {
                let (size, kind) = size();
                (size > max as f64).then(|| (format!("validation.max.{kind}"), None, vec![("max", max.to_string())]))
            }
            Rule::Between(min, max) => {
                let (size, kind) = size();
                (size < min as f64 || size > max as f64).then(|| {
                    (
                        format!("validation.between.{kind}"),
                        None,
                        vec![("min", min.to_string()), ("max", max.to_string())],
                    )
                })
            }
            Rule::Size(expected) => {
                let (size, kind) = size();
                (size != expected as f64).then(|| {
                    (
                        format!("validation.size.{kind}"),
                        None,
                        vec![("size", expected.to_string())],
                    )
                })
            }
            Rule::Alpha => plain(!value.and_then(Value::as_str).is_some_and(is_alpha), "validation.alpha"),
            Rule::In(choices) => {
                let text = value.and_then(scalar_text);
                plain(
                    !text.is_some_and(|text| choices.contains(&text.as_str())),
                    "validation.in",
                )
            }
            Rule::After(other) | Rule::AfterOrEqual(other) => {
                let after = matches!(rule, Rule::After(_));
                let ok = match format {
                    Some(format) => self.in_date_order(value, other, format, after),
                    // Laravel's `compareDates`: an other field that is missing or no date compares
                    // as `false`, which every timestamp is greater than.
                    None => match (date(value), date(self.get(other))) {
                        (None, _) => false,
                        (Some(_), None) => true,
                        (Some(this), Some(that)) if after => this > that,
                        (Some(this), Some(that)) => this >= that,
                    },
                };
                let key = if after {
                    "validation.after"
                } else {
                    "validation.after_or_equal"
                };
                (!ok).then(|| (key.to_owned(), Some(("date", other)), Vec::new()))
            }
            // Laravel's `compareDates`: a value that is no date compares as `false`, which is before
            // every timestamp, so only the `date` rule reports it.
            Rule::Before(limit) => {
                let ok = match (date(value), super::date::parse(limit)) {
                    (None, _) => true,
                    (Some(this), Some(limit)) => this < limit,
                    (Some(_), None) => false,
                };
                (!ok).then(|| ("validation.before".to_owned(), None, vec![("date", limit.to_owned())]))
            }
            Rule::Prohibits(other) => (filled(value) && filled(self.get(other)))
                .then(|| ("validation.prohibits".to_owned(), Some(("other", other)), Vec::new())),
        };

        let Some((key, other, mut replace)) = failed else {
            return Ok(None);
        };
        if let Some((name, other)) = other {
            replace.push((name, attribute_name(other).await?));
        }
        let attribute = match self.attributes.iter().find(|(custom, _)| *custom == field) {
            Some((_, name)) => name.clone(),
            None => attribute_name(field).await?,
        };
        let mut all = vec![("attribute", attribute.as_str())];
        all.extend(replace.iter().map(|(name, value)| (*name, value.as_str())));

        Ok(Some(trans_with(&key, &all).await?))
    }
}

impl Validator<'_> {
    /// Laravel's `checkDateTimeOrder` for a field with a `date_format` rule: both sides read with
    /// that format, else as any date. An other field that is `null` or missing passes, even when
    /// this one is no date.
    fn in_date_order(&self, value: Option<&Value>, other: &str, format: &str, after: bool) -> bool {
        let read = |text: &str| {
            from_format(text, format)
                .or_else(|| super::date::parse(text))
                .or_else(|| day_month_or_month_day(text))
        };
        let Some(text) = value.and_then(Value::as_str) else {
            return false;
        };
        let Some(other) = self.get(other).filter(|other| !other.is_null()) else {
            return true;
        };

        match (read(text), other.as_str().and_then(read)) {
            (Some(this), Some(that)) if after => this > that,
            (Some(this), Some(that)) => this >= that,
            _ => false,
        }
    }
}

/// Laravel's `getDisplayableAttribute` for a field name: its `validation.attributes` entry, else
/// the name with spaces for underscores.
pub async fn attribute_name(field: &str) -> laravel::Result<String> {
    let key = format!("validation.attributes.{field}");
    let translated = trans_with(&key, &[]).await?;
    if translated != key {
        return Ok(translated);
    }

    Ok(snake(field).replace('_', " "))
}

/// Laravel's `Str::snake`: an underscore before every capital that follows another character.
fn snake(field: &str) -> String {
    let mut out = String::with_capacity(field.len() + 4);
    for (index, character) in field.chars().enumerate() {
        if character.is_uppercase() && index > 0 {
            out.push('_');
        }
        out.extend(character.to_lowercase());
    }
    out
}

/// Laravel's `date_format` for the formats this app validates: the text must be exactly what
/// formatting the parsed time would print again. `H:i` and `Y-m-d` are used.
fn matches_format(text: &str, format: &str) -> bool {
    match format {
        "Y-m-d" => from_format(text, format)
            .is_some_and(|date| format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day()) == text),
        "H:i" => {
            let bytes = text.as_bytes();
            bytes.len() == 5
                && bytes[2] == b':'
                && text[..2]
                    .parse::<u8>()
                    .is_ok_and(|hour| hour < 24 && bytes[0].is_ascii_digit())
                && text[3..]
                    .parse::<u8>()
                    .is_ok_and(|minute| minute < 60 && bytes[3].is_ascii_digit())
        }
        _ => false,
    }
}

/// `DateTime::createFromFormat('!'.$format, $text)` for `Y-m-d`: four digits, then one or two
/// for the month and the day, each rolling over past its end as PHP does.
fn from_format(text: &str, format: &str) -> Option<laravel::time::civil::DateTime> {
    if format != "Y-m-d" {
        return None;
    }
    let mut parts = text.split('-');
    let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
    let digits = |part: &str, widths: std::ops::RangeInclusive<usize>| {
        (widths.contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit()))
            .then(|| part.parse::<i32>().ok())
            .flatten()
    };
    let (year, month, day) = (digits(year, 4..=4)?, digits(month, 1..=2)?, digits(day, 1..=2)?);
    if parts.next().is_some() {
        return None;
    }

    rolled_over(year, month, day)
}

/// Two of the formats `date_create` reads beyond the ones `date::parse` knows: the pointed date
/// (`d.m.Y`, `d-m-Y`) and the American one (`m/d/Y`). A day past the month's end rolls over.
fn day_month_or_month_day(text: &str) -> Option<laravel::time::civil::DateTime> {
    static POINTED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\A(0?[1-9]|[12][0-9]|3[01])[.\t-](0?[1-9]|1[0-2])[.-]([0-9]{4})\z").expect("the pattern compiles")
    });
    static AMERICAN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\A(0?[1-9]|1[0-2])/(0?[1-9]|[12][0-9]|3[01])/([0-9]{4})\z").expect("the pattern compiles")
    });

    let (captures, day, month) = match POINTED.captures(text) {
        Some(captures) => (captures, 1, 2),
        None => (AMERICAN.captures(text)?, 2, 1),
    };
    let number = |index: usize| captures[index].parse::<i32>().ok();

    rolled_over(number(3)?, number(month)?, number(day)?)
}

/// PHP's date arithmetic for a month or day past its end: January 1st, plus the months, plus the
/// days.
fn rolled_over(year: i32, month: i32, day: i32) -> Option<laravel::time::civil::DateTime> {
    use laravel::time::ToSpan;

    laravel::time::civil::Date::new(i16::try_from(year).ok()?, 1, 1)
        .ok()?
        .checked_add((month - 1).months())
        .ok()?
        .checked_add((day - 1).days())
        .ok()
        .map(|date| date.at(0, 0, 0, 0))
}

/// Laravel's `alpha` rule: `/\A[\pL\pM]+\z/u`.
fn is_alpha(text: &str) -> bool {
    static PATTERN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\A[\pL\pM]+\z").expect("the pattern compiles"));

    PATTERN.is_match(text)
}

/// `presentOrRuleIsImplicit`'s `is_string($value) && trim($value) === ''`, with PHP's `trim`
/// characters.
fn blank(value: Option<&Value>) -> bool {
    value
        .and_then(Value::as_str)
        .is_some_and(|text| text.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B']).is_empty())
}

/// Laravel's `validateRequired`: not missing, not `null`, not blank text and not an empty list.
pub fn filled(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::String(text)) => !text.trim().is_empty(),
        Some(Value::Array(list)) => !list.is_empty(),
        Some(Value::Object(map)) => !map.is_empty(),
        Some(_) => true,
    }
}

/// `filter_var($value, FILTER_VALIDATE_INT)`, which reads `"12"` and `12.0` as 12.
pub fn integer(value: Option<&Value>) -> Option<i64> {
    match value? {
        Value::Number(number) => number.as_i64().or_else(|| {
            number
                .as_f64()
                .filter(|float| float.fract() == 0.0)
                .map(|float| float as i64)
        }),
        Value::String(text) => super::filter::int(text),
        Value::Bool(true) => Some(1),
        _ => None,
    }
}

/// PHP's `is_numeric`, as a float.
pub fn number(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => {
            let text = text.trim_start_matches([' ', '\t', '\n', '\r', '\x0B', '\x0C']);
            let text = text.trim_end_matches([' ', '\t', '\n', '\r', '\x0B', '\x0C']);
            let plain = text.strip_prefix(['+', '-']).unwrap_or(text);
            let looks_numeric = plain.starts_with(|c: char| c.is_ascii_digit() || c == '.')
                && plain
                    .chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'));
            if looks_numeric { super::numeric(text) } else { None }
        }
        _ => None,
    }
}

/// Laravel's `validateBoolean`: `true`, `false`, `0`, `1`, `"0"` and `"1"`.
fn boolean(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(_)) => true,
        Some(Value::Number(number)) => matches!(number.as_i64(), Some(0 | 1)),
        Some(Value::String(text)) => text == "0" || text == "1",
        _ => false,
    }
}

/// A date the `date` rule accepts, as wall-clock time.
pub fn date(value: Option<&Value>) -> Option<laravel::time::civil::DateTime> {
    match value? {
        Value::String(text) => super::date::parse(text),
        _ => None,
    }
}

/// `(string) $value` of a scalar, which `in` and `enum` compare.
fn scalar_text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(true) => Some("1".to_owned()),
        Value::Bool(false) => Some(String::new()),
        _ => None,
    }
}

/// Laravel's `getSize`: a number when the field has a numeric rule, a list's length, else the
/// text's length in characters. The second value names the message variant, which
/// `getAttributeType` takes from the rules, not from the value.
fn size(value: Option<&Value>, rules: &[Rule<'_>]) -> (f64, &'static str) {
    let numeric = rules.iter().any(|rule| matches!(rule, Rule::Numeric | Rule::Integer));
    let kind = if numeric {
        "numeric"
    } else if rules.iter().any(|rule| matches!(rule, Rule::Array)) {
        "array"
    } else {
        "string"
    };
    if numeric && let Some(number) = number(value) {
        return (number, kind);
    }
    let size = match value {
        Some(Value::Array(list)) => list.len(),
        Some(Value::Object(map)) => map.len(),
        Some(Value::String(text)) => text.chars().count(),
        Some(Value::Number(number)) => number.to_string().chars().count(),
        _ => 0,
    };

    (size as f64, kind)
}

/// Laravel's `Str::isUrl`: a known scheme, an optional user, a domain name, IPv4 or bracketed IPv6
/// host, then an optional port, path, query and fragment.
pub fn is_url(value: &str) -> bool {
    static PATTERN: LazyLock<Regex> = LazyLock::new(|| url_pattern(include_str!("url_schemes.txt")));

    PATTERN.is_match(value)
}

/// `Str::isUrl($value, $protocols)`: the same pattern with only the given schemes.
pub fn is_url_with(value: &str, schemes: &[&str]) -> bool {
    url_pattern(
        &schemes
            .iter()
            .map(|scheme| regex::escape(scheme))
            .collect::<Vec<_>>()
            .join("|"),
    )
    .is_match(value)
}

fn url_pattern(schemes: &str) -> Regex {
    let pattern = [
        r"(?xi)^(",
        schemes,
        r")://",
        r"(((?:[_.\pL\pN-]|%[0-9A-Fa-f]{2})+:)?((?:[_.\pL\pN-]|%[0-9A-Fa-f]{2})+)@)?",
        r"(",
        r"  (?: (?: (?:[\pL\pN\pS\pM\-_]+\.)+ (?: (?:xn--[a-z0-9-]+) | (?:[\pL\pN\pM]+) ) ) | [a-z0-9\-_]+ )\.?",
        r"  | \d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}",
        r"  | \[ [0-9a-f:.]+ \]",
        r")",
        r"(:[0-9]+)?",
        r"(?:/ (?:[\pL\pN\-._~!$&'()*+,;=:@]|%[0-9A-Fa-f]{2})* )*",
        r"(?:\? (?:[\pL\pN\-._~!$&'\[\]()*+,;=:@/?]|%[0-9A-Fa-f]{2})* )?",
        r"(?:\# (?:[\pL\pN\-._~!$&'()*+,;=:@/?]|%[0-9A-Fa-f]{2})* )?",
        r"\n?$",
    ]
    .concat();

    Regex::new(&pattern).expect("the URL pattern compiles")
}

/// Laravel's `TrimStrings` and `ConvertEmptyStringsToNull`, applied to a whole JSON body.
pub fn clean(value: &mut Value) {
    match value {
        Value::String(text) => {
            let trimmed = super::str_trim(text);
            if trimmed.is_empty() {
                *value = Value::Null;
            } else if trimmed.len() != text.len() {
                *text = trimmed.to_owned();
            }
        }
        Value::Array(list) => list.iter_mut().for_each(clean),
        Value::Object(map) => map.values_mut().for_each(clean),
        _ => {}
    }
}
