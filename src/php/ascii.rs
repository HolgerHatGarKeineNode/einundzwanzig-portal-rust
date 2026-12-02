use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Deserialize;

static REPLACEMENTS: LazyLock<Replacements> = LazyLock::new(Replacements::load);

/// PHP's `Str::ascii($value)`: voku/portable-ascii with its default `en` language.
///
/// Stands in for the framework's `Str::ascii` (strings.md), which uses `deunicode` and
/// transliterates differently: `東京` becomes `Dong Jing` there and disappears here. Values the
/// PHP app published can only be reproduced with the PHP replacement table.
pub fn fold(value: &str) -> String {
    if value.bytes().all(is_printable) {
        return value.to_owned();
    }

    let replaced = REPLACEMENTS.apply(value);
    if replaced.bytes().all(is_printable) {
        return replaced;
    }

    replaced
        .replace("\r\n", " ")
        .replace(['\n', '\r', '\t'], " ")
        .chars()
        .filter(|&char| matches!(char, '\x09' | '\x10' | '\x13' | '\x0A' | '\x0D' | ' '..='~'))
        .collect()
}

fn is_printable(byte: u8) -> bool {
    (0x20..=0x7E).contains(&byte)
}

#[derive(Deserialize)]
struct Replacements {
    map: HashMap<String, String>,
    #[serde(skip)]
    longest_key: usize,
}

impl Replacements {
    fn load() -> Self {
        let mut replacements: Self =
            serde_json::from_str(include_str!("ascii_map.json")).expect("the bundled ASCII map is valid JSON");
        replacements.longest_key = replacements
            .map
            .keys()
            .map(|key| key.chars().count())
            .max()
            .unwrap_or(0);

        replacements
    }

    /// PHP's `strtr($value, $map)`: the longest key wins at each position, and replaced text is never rescanned.
    fn apply(&self, value: &str) -> String {
        let mut result = String::with_capacity(value.len());
        let mut rest = value;

        'scan: while let Some(first) = rest.chars().next() {
            let boundaries: Vec<usize> = rest
                .char_indices()
                .map(|(index, _)| index)
                .skip(1)
                .chain([rest.len()])
                .take(self.longest_key)
                .collect();

            for &end in boundaries.iter().rev() {
                if let Some(replacement) = self.map.get(&rest[..end]) {
                    result.push_str(replacement);
                    rest = &rest[end..];
                    continue 'scan;
                }
            }

            result.push(first);
            rest = &rest[first.len_utf8()..];
        }

        result
    }
}
