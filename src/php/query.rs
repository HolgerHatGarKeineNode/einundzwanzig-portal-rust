//! `$request->query()` as a PHP form request sees it: `parse_str` of the query string, after
//! Laravel's `TrimStrings` and `ConvertEmptyStringsToNull`.

use std::cmp::Ordering;

use serde_json::{Map, Value};

/// PHP's default `max_input_nesting_level`.
const MAX_NESTING: usize = 64;

/// Every parameter of the query string, keyed as PHP registers it: `+` and `%XX` decoded, leading
/// spaces dropped, a space or `.` in the name turned into `_`, `name[]` appended to a list and
/// `name[key]` set in a map. A later plain `name` replaces an earlier one, and a key nested more
/// than 64 levels deep removes its whole variable.
pub fn parse(query: &str) -> Map<String, Value> {
    let mut input = Map::new();
    for pair in query.split('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let key = decode(key);
        let Some((name, segments, levels)) = key_segments(&key) else {
            continue;
        };
        if levels > MAX_NESTING {
            input.remove(&name);
            continue;
        }
        insert(&mut input, name, &segments, clean(&decode(value)), false);
    }

    input
}

/// Symfony's `Request::getQueryString()`: the parameters as `HeaderUtils::parseQuery` reads them,
/// names kept as sent and values untrimmed, sorted by name (`ksort`) and rebuilt with
/// `http_build_query(..., PHP_QUERY_RFC3986)`; `None` for an empty query.
///
/// Names and values carry their decoded bytes one char per byte (U+0000 to U+00FF), so an escape
/// that is not UTF-8 comes back as it was sent, and comparing them compares their bytes.
pub fn normalize(query: &str) -> Option<String> {
    let mut input = Map::new();
    for pair in query.split('&') {
        let pair = pair.split('\0').next().unwrap_or_default();
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let key = carried(&decode_bytes(key));
        let key = key.split('\0').next().unwrap_or_default().trim_start_matches(' ');
        let (base, brackets) = key.split_at(key.find('[').unwrap_or(key.len()));
        if base.is_empty() {
            continue;
        }
        let Some((_, segments, levels)) = key_segments(&format!("x{brackets}")) else {
            continue;
        };
        if levels > MAX_NESTING {
            input.remove(base);
            continue;
        }
        let name = if segments.is_empty() { key } else { base };
        let value = Value::String(carried(&decode_bytes(value)));
        insert(&mut input, name.to_owned(), &segments, value, true);
    }

    // A binary insertion keeps `ksort`'s stable order and, unlike `sort_by`, cannot panic when PHP's
    // comparison is not transitive (`9` < `1e1` < `1f` < `9`).
    let mut sorted: Vec<(String, Value)> = Vec::new();
    for (key, value) in input {
        let at = sorted.partition_point(|(other, _)| ksort_order(other, &key) != Ordering::Greater);
        sorted.insert(at, (key, value));
    }
    let mut built = Vec::new();
    for (key, value) in &sorted {
        build(&encode(key), value, &mut built);
    }

    (!built.is_empty()).then(|| built.join("&"))
}

/// PHP 8's comparison of two array keys: numerically if both are numeric strings, else bytewise.
fn ksort_order(left: &str, right: &str) -> Ordering {
    match (numeric(left), numeric(right)) {
        (Some(_), Some(_)) if let (Ok(left), Ok(right)) = (left.parse::<i64>(), right.parse::<i64>()) => {
            left.cmp(&right)
        }
        (Some(left), Some(right)) => left.partial_cmp(&right).unwrap_or(Ordering::Equal),
        _ => left.cmp(right),
    }
}

/// `is_numeric`: an optionally signed decimal with an optional exponent, whitespace around it allowed.
fn numeric(key: &str) -> Option<f64> {
    let number = key.trim_matches([' ', '\t', '\n', '\r', '\x0B', '\x0C']);
    let unsigned = number.strip_prefix(['+', '-']).unwrap_or(number);
    let (mantissa, exponent) = match unsigned.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, Some(exponent)),
        None => (unsigned, None),
    };
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let mantissa_ok = (whole.is_empty() || digits(whole))
        && (fraction.is_empty() || digits(fraction))
        && (digits(whole) || digits(fraction));
    let exponent_ok = exponent.is_none_or(|exponent| digits(exponent.strip_prefix(['+', '-']).unwrap_or(exponent)));

    (mantissa_ok && exponent_ok).then(|| number.parse().ok()).flatten()
}

/// Bytes as chars of the same value, U+0000 to U+00FF.
fn carried(bytes: &[u8]) -> String {
    bytes.iter().map(|&byte| char::from(byte)).collect()
}

/// `rawurlencode` of the bytes a [`carried`] string stands for.
fn encode(carried: &str) -> String {
    super::rawurlencode_bytes(&carried.chars().map(|character| character as u8).collect::<Vec<_>>())
}

/// One parameter as `http_build_query` writes it: `name=value`, a nested key as `name%5Bkey%5D`.
fn build(prefix: &str, value: &Value, built: &mut Vec<String>) {
    let child = |key: &str| format!("{prefix}%5B{}%5D", encode(key));
    match value {
        Value::String(text) => built.push(format!("{prefix}={}", encode(text))),
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                build(&child(&index.to_string()), item, built);
            }
        }
        Value::Object(map) => {
            for (key, item) in map {
                build(&child(key), item, built);
            }
        }
        _ => {}
    }
}

/// PHP's `php_register_variable_ex`: the base name up to the first `[` that is closed, the
/// bracketed segments after it, and the nesting level it counts, one for every `[` it opens, so
/// also for a trailing one that is never closed.
fn key_segments(key: &str) -> Option<(String, Vec<String>, usize)> {
    let key = key.trim_start_matches(' ');
    let (base, mut rest) = match key.find('[') {
        Some(open) if key[open..].contains(']') => (&key[..open], &key[open..]),
        _ => (key, ""),
    };
    let name: String = base
        .chars()
        .map(|character| {
            if matches!(character, ' ' | '.' | '[') {
                '_'
            } else {
                character
            }
        })
        .collect();
    if name.is_empty() {
        return None;
    }

    let mut segments = Vec::new();
    while let Some(stripped) = rest.strip_prefix('[') {
        let Some(close) = stripped.find(']') else { break };
        segments.push(stripped[..close].to_owned());
        rest = &stripped[close + 1..];
    }
    let levels = segments.len() + usize::from(rest.starts_with('['));

    Some((name, segments, levels))
}

/// `next_free` appends `[]` to a map at its highest integer key plus one, as PHP does; without it
/// the map's length is the key.
fn insert(input: &mut Map<String, Value>, name: String, segments: &[String], value: Value, next_free: bool) {
    let Some((first, rest)) = segments.split_first() else {
        input.insert(name, value);
        return;
    };
    let slot = input.entry(name).or_insert(Value::Null);
    insert_segment(slot, first, rest, value, next_free);
}

/// One bracketed segment: `[]`, or a key that continues a list, appends; any other key makes a map.
fn insert_segment(target: &mut Value, segment: &str, rest: &[String], value: Value, next_free: bool) {
    if !target.is_array() && !target.is_object() {
        *target = Value::Array(Vec::new());
    }
    let next = |slot: &mut Value| match rest.split_first() {
        Some((segment, rest)) => insert_segment(slot, segment, rest, value, next_free),
        None => *slot = value,
    };

    if let Value::Array(items) = target {
        if segment.is_empty() || segment.parse::<usize>().ok() == Some(items.len()) {
            items.push(Value::Null);
            next(items.last_mut().expect("an item was just pushed"));
            return;
        }
        let map = items
            .drain(..)
            .enumerate()
            .map(|(index, item)| (index.to_string(), item))
            .collect();
        *target = Value::Object(map);
    }
    let Value::Object(map) = target else {
        unreachable!("the target is a map by now")
    };
    let key = if segment.is_empty() && next_free {
        next_free_key(map).to_string()
    } else if segment.is_empty() {
        map.len().to_string()
    } else {
        segment.to_owned()
    };
    next(map.entry(key).or_insert(Value::Null));
}

/// PHP's `nNextFreeElement`: one past the highest integer key, negative ones included, else 0.
fn next_free_key(map: &Map<String, Value>) -> i64 {
    map.keys()
        .filter_map(|key| key.parse::<i64>().ok().filter(|number| number.to_string() == *key))
        .filter_map(|number| number.checked_add(1))
        .max()
        .unwrap_or(0)
}

/// `urldecode`, read as UTF-8 with invalid bytes replaced.
fn decode(text: &str) -> String {
    String::from_utf8_lossy(&decode_bytes(text)).into_owned()
}

/// `urldecode`: `+` is a space and `%XX` a byte; a `%` without two hex digits stays as it is.
fn decode_bytes(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = |at: usize| bytes.get(at).and_then(|byte| (*byte as char).to_digit(16));
        match bytes[index] {
            b'+' => decoded.push(b' '),
            b'%' if let (Some(high), Some(low)) = (hex(index + 1), hex(index + 2)) => {
                decoded.push((high * 16 + low) as u8);
                index += 2;
            }
            byte => decoded.push(byte),
        }
        index += 1;
    }

    decoded
}

/// `TrimStrings` with `Str::trim`, then `ConvertEmptyStringsToNull`.
fn clean(value: &str) -> Value {
    let trimmed = super::str_trim(value);
    if trimmed.is_empty() {
        Value::Null
    } else {
        Value::String(trimmed.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn keys_and_values_are_read_as_php_reads_them() {
        let input =
            parse("a.b=1&%20x=+2+&meetup_id[]=1&meetup_id[]=&empty=&list[0]=a&list[1]=b&map[k]=v&same=1&same=2");

        assert_eq!(
            Value::Object(input),
            json!({
                "a_b": "1",
                "x": "2",
                "meetup_id": ["1", null],
                "empty": null,
                "list": ["a", "b"],
                "map": { "k": "v" },
                "same": "2",
            })
        );
    }

    fn depth(mut value: &Value) -> usize {
        let mut depth = 0;
        while let Some(first) = value.as_array().and_then(|items| items.first()) {
            depth += 1;
            value = first;
        }
        depth
    }

    /// `parse_str` at PHP's default `max_input_nesting_level` of 64, printed by PHP 8.5.
    #[test]
    fn a_key_nested_past_64_levels_removes_its_variable() {
        let nested = |levels: usize| format!("a{}=1", "[]".repeat(levels));

        assert_eq!(depth(&parse(&nested(64))["a"]), 64);
        assert!(!parse(&nested(65)).contains_key("a"));
        assert_eq!(
            Value::Object(parse(&format!("a=1&{}&b=2", nested(65)))),
            json!({ "b": "2" })
        );
        assert!(!parse(&format!("a[]=1&{}", nested(65))).contains_key("a"));
        assert_eq!(parse(&format!("{}&a=1", nested(65)))["a"], "1");
        assert!(!parse(&nested(100_000)).contains_key("a"));
        // A trailing `[` that is never closed still opens a level.
        let open = |levels: usize, tail: &str| format!("a{}[{tail}=1", "[]".repeat(levels));
        assert!(!parse(&open(64, "")).contains_key("a"));
        assert!(!parse(&open(64, "x")).contains_key("a"));
        assert_eq!(depth(&parse(&open(63, ""))["a"]), 63);
    }

    /// `Request::normalizeQueryString` of the same queries, printed by Symfony in OLD's vendor
    /// under PHP 8.5.
    #[test]
    fn a_query_is_normalized_as_symfony_normalizes_it() {
        let cases = [
            ("ref=flyer&b=2&a=1", "a=1&b=2&ref=flyer"),
            ("utm=a+b", "utm=a%20b"),
            ("utm=a%20b", "utm=a%20b"),
            ("z=1&a.b=2&a b=3", "a%20b=3&a.b=2&z=1"),
            (
                "x[b]=1&x[a]=2&c[]=1&c[]=2",
                "c%5B0%5D=1&c%5B1%5D=2&x%5Bb%5D=1&x%5Ba%5D=2",
            ),
            ("flag&e=", "e=&flag="),
            ("B=1&a=2&10=x&9=y", "9=y&10=x&B=1&a=2"),
            ("q=%C3%A4~*", "q=%C3%A4~%2A"),
            ("a=1&a=2", "a=2"),
            ("k=v%26w", "k=v%26w"),
            ("%20lead=1&a[b=2", "a%5Bb=2&lead=1"),
            // Escapes that are not UTF-8 come back as sent.
            ("q=M%FCnchen", "q=M%FCnchen"),
            ("q=%FF", "q=%FF"),
            ("q=%C3", "q=%C3"),
            ("q=caf%E9&r=%E2%82", "q=caf%E9&r=%E2%82"),
            ("M%FCnchen=1", "M%FCnchen=1"),
            // Numeric names in numeric order, anything else bytewise.
            ("1e1=a&9=b", "9=b&1e1=a"),
            ("1e1=a&2=b&B=c", "2=b&1e1=a&B=c"),
            ("10=x&5a=y", "10=x&5a=y"),
            (".5=a&1=b", ".5=a&1=b"),
            ("5.=a&4=b", "4=b&5.=a"),
            ("-1=a&0=b", "-1=a&0=b"),
            ("0x1A=a&1=b", "0x1A=a&1=b"),
            ("05=a&4=b", "4=b&05=a"),
            ("inf=a&1=b", "1=b&inf=a"),
            // `[]` takes the next free integer key.
            (
                "a[]=1&a[]=2&a[5]=3&a[]=4",
                "a%5B0%5D=1&a%5B1%5D=2&a%5B5%5D=3&a%5B6%5D=4",
            ),
            ("a[x]=1&a[]=2", "a%5Bx%5D=1&a%5B0%5D=2"),
            ("a[-5]=1&a[]=2", "a%5B-5%5D=1&a%5B-4%5D=2"),
            ("a[05]=1&a[]=2", "a%5B05%5D=1&a%5B0%5D=2"),
        ];
        for (query, normalized) in cases {
            assert_eq!(normalize(query).as_deref(), Some(normalized), "{query}");
        }
        assert_eq!(normalize(""), None);
    }

    #[test]
    fn values_are_trimmed_as_trim_strings_trims_them() {
        let input = parse("country=%C2%A0cz&id=%E2%80%8B5&from=today%C2%A0&inner=a%C2%A0b");

        assert_eq!(
            Value::Object(input),
            json!({ "country": "cz", "id": "5", "from": "today", "inner": "a\u{A0}b" })
        );
    }
}
