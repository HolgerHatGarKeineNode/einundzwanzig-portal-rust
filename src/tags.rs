//! The PHP app's tag vocabulary rules: `config('einundzwanzig.tag_*')`, `TagEditorGate`,
//! `TagLocales` and the picker's options and inline creation.

use std::collections::BTreeMap;

use laravel::db::Json;
use serde::Serialize;

use crate::config::localization::Localization;
use crate::localization::LOCALES;
use crate::models::{Tag, User};

/// `einundzwanzig.tags.require_approval`, `false` in the PHP config since issue #143: every
/// signed-in user creates tags outright and every tag is selectable.
pub const REQUIRE_APPROVAL: bool = false;

/// `einundzwanzig.tag_editors`: who reaches the moderation screen.
const EDITORS: [&str; 7] = [
    "npub1pt0kw36ue3w2g4haxq3wgm6a2fhtptmzsjlc2j2vphtcgle72qesgpjyc6",
    "npub1gvqkjccl9urg93svaw60jqkk3ux8r3ycl5t3rlvc9uzjeu0agfuss8x8qy",
    "npub10t8npnmqhpwx9w8k232kess7gqtdlr6kqjemdzf8jnughwqd0gwsez0924",
    "npub1r8343wqpra05l3jnc4jud4xz7vlnyeslf7gfsty7ahpf92rhfmpsmqwym8",
    "npub17fqtu2mgf7zueq2kdusgzwr2lqwhgfl2scjsez77ddag2qx8vxaq3vnr8y",
    "npub1v4lgwjv7qfn3t7qjscpsgz9vqvspf6hecdp2ckgp0dz89uqn5slsgrhw3p",
    "npub14r770s5wrqpm8jmzur5arnm9aum9x0wasaxwczael54xhjggl7ws5lygc6",
];

/// `TagPolicy::create`: with approval off everyone creates outright, else only tag editors.
pub fn can_create_directly(user: &User) -> bool {
    !REQUIRE_APPROVAL || is_editor(user)
}

/// The tag types the picker serves; the moderation screen ranks its groups in this order.
pub const TYPES: [&str; 3] = ["meetup_event", "course", "library_item"];

/// `TagEditorGate::allows`: the user's `nostr` identity is a listed npub, or the hex key of one.
pub fn is_editor(user: &User) -> bool {
    let Some(identity) = user.nostr.as_deref().filter(|identity| !identity.is_empty()) else {
        return false;
    };
    if EDITORS.contains(&identity) {
        return true;
    }

    crate::login::nostr::npub(&identity.to_lowercase()).is_some_and(|npub| EDITORS.contains(&npub.as_str()))
}

/// `TagLocales::current()`: the request's locale when tags carry it, else the fallback locale.
pub fn current_locale() -> String {
    let locale = crate::localization::locale();
    if LOCALES.contains(&locale.as_str()) {
        return locale;
    }
    let fallback = laravel::config().section::<Localization>().fallback_locale.clone();
    if LOCALES.contains(&fallback.as_str()) {
        fallback
    } else {
        LOCALES[0].to_owned()
    }
}

/// One row of the picker.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PickerOption {
    id: i64,
    name: String,
    featured: bool,
    pending: bool,
    substituted_locale: Option<String>,
    aliases: Vec<String>,
}

impl PickerOption {
    fn of(tag: &Tag, locale: &str) -> Self {
        let display = tag.display_locale(locale);
        Self {
            id: tag.id,
            name: tag.display_name(locale).to_owned(),
            featured: tag.featured,
            pending: REQUIRE_APPROVAL && tag.approved_at.is_none(),
            substituted_locale: display.filter(|display| *display != locale).map(str::to_owned),
            aliases: aliases(tag),
        }
    }
}

/// `getOptionsProperty`: every tag of the type in `order_column` order, the featured ones first.
pub async fn options(kind: &str) -> laravel::Result<Vec<PickerOption>> {
    let locale = crate::localization::locale();
    let mut tags = Tag::query()
        .filter(Tag::kind.eq(kind))
        .order_by(Tag::order_column)
        .get()
        .await?;
    tags.sort_by_key(|tag| !tag.featured);

    Ok(tags.iter().map(|tag| PickerOption::of(tag, &locale)).collect())
}

/// `createTag`: the typed name as a new tag in the current tag locale only, or the existing tag
/// of the type that carries that name in any locale. `None` for a name outside 2 to 60 characters.
pub async fn create(name: &str, kind: &str, user: &User) -> laravel::Result<Option<PickerOption>> {
    let name = squish(name);
    if !(2..=60).contains(&name.chars().count()) {
        return Ok(None);
    }
    let locale = crate::localization::locale();

    let needle = name.to_lowercase();
    let same_type = Tag::query().filter(Tag::kind.eq(kind)).order_by(Tag::id).get().await?;
    if let Some(existing) = same_type.iter().find(|tag| {
        LOCALES
            .iter()
            .any(|each| tag.name.get(*each).is_some_and(|name| name.to_lowercase() == needle))
    }) {
        return Ok(Some(PickerOption::of(existing, &locale)));
    }

    let tag_locale = current_locale();
    let order_column = Tag::query().max(Tag::order_column).await?.unwrap_or(0) + 1;
    let tag = Tag::create()
        .kind(Some(kind.to_owned()))
        .name(Json(BTreeMap::from([(tag_locale.clone(), name.clone())])))
        .slug(Json(BTreeMap::from([(tag_locale.clone(), slug(&name))])))
        .source_locale(Some(tag_locale))
        .icon("tag".to_owned())
        .featured(false)
        .approved_at(Some(crate::php::date::stored_now()?))
        .order_column(Some(order_column))
        .created_by(Some(user.id))
        .await?;

    Ok(Some(PickerOption::of(&tag, &locale)))
}

/// `trim(preg_replace('/\s+/u', ' ', $name))` of the picker and the moderation screen.
pub fn squish(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// spatie/laravel-tags' slugger is `Str::slug($name)`, whose language is `en`: the German umlauts
/// lose their dots instead of becoming `ae`, `oe`, `ue` as in `php::slug::slug`.
fn slug(name: &str) -> String {
    let plain: String = name
        .chars()
        .map(|letter| match letter {
            'ä' => 'a',
            'ö' => 'o',
            'ü' => 'u',
            'Ä' => 'A',
            'Ö' => 'O',
            'Ü' => 'U',
            other => other,
        })
        .collect();

    crate::php::slug::slug(&plain)
}

/// `aliasesFor`: every tag locale's name and slug, blanks and repeats dropped.
fn aliases(tag: &Tag) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for locale in LOCALES {
        for alias in [tag.name.get(locale), tag.slug.get(locale)].into_iter().flatten() {
            if !alias.is_empty() && !out.contains(alias) {
                out.push(alias.clone());
            }
        }
    }
    out
}
