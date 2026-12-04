use std::future::Future;

use super::ascii;

/// spatie/laravel-sluggable's default `maximumLength`, applied to the source text in bytes.
const MAX_SOURCE_BYTES: usize = 250;

/// voku/portable-ascii's `de` entries, which `usingLanguage(config('app.locale'))` lays over the
/// default map: `Köln` becomes `koeln`, not `koln`.
const GERMAN: [(char, &str); 8] = [
    ('Ä', "Ae"),
    ('Ö', "Oe"),
    ('Ü', "Ue"),
    ('ä', "ae"),
    ('ö', "oe"),
    ('ü', "ue"),
    ('ß', "ss"),
    ('ẞ', "SS"),
];

/// Laravel's `Str::slug($title, '-', 'de')`.
pub fn slug(title: &str) -> String {
    let mut german = String::with_capacity(title.len());
    for character in title.chars() {
        match GERMAN.iter().find(|(from, _)| *from == character) {
            Some((_, to)) => german.push_str(to),
            None => german.push(character),
        }
    }
    slugify(&german)
}

/// `Str::slug($title)` in its default language, English: no German transliteration first.
pub fn english(title: &str) -> String {
    slugify(title)
}

fn slugify(title: &str) -> String {
    let folded = ascii::fold(title).replace('_', "-").replace('@', "-at-");

    let mut slug = String::with_capacity(folded.len());
    let mut pending_separator = false;
    for character in folded.to_lowercase().chars() {
        if character == '-' || matches!(character, ' ' | '\t' | '\n' | '\r' | '\x0B' | '\x0C') {
            pending_separator = true;
        } else if character.is_alphanumeric() {
            if pending_separator && !slug.is_empty() {
                slug.push('-');
            }
            pending_separator = false;
            slug.push(character);
        }
    }

    slug
}

/// `HasSlug::generateSlug` on create: the slug of `source`, made unique with `-1`, `-2`, ... while
/// `taken` finds another row holding it. An empty slug is never kept.
pub async fn unique<F, Fut>(source: &str, mut taken: F) -> laravel::Result<String>
where
    F: FnMut(String) -> Fut,
    Fut: Future<Output = laravel::Result<bool>>,
{
    let mut end = source.len().min(MAX_SOURCE_BYTES);
    while !source.is_char_boundary(end) {
        end -= 1;
    }
    let original = slug(&source[..end]);

    let mut candidate = original.clone();
    let mut suffix = 1;
    while candidate.is_empty() || taken(candidate.clone()).await? {
        candidate = format!("{original}-{suffix}");
        suffix += 1;
    }

    Ok(candidate)
}

#[cfg(test)]
mod tests {
    use super::slug;

    #[test]
    fn slugs_as_laravel_does_in_german() {
        assert_eq!(slug("Einundzwanzig Köln"), "einundzwanzig-koeln");
        assert_eq!(slug("  Straße_am @ See -- 2 "), "strasse-am-at-see-2");
        assert_eq!(slug("Zürich (CH)"), "zuerich-ch");
        assert_eq!(slug("Łódź"), "lodz");
    }
}
