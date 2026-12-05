//! `tags.moderation`: the tag editors' queue and vocabulary screen. The Livewire actions are
//! sub-resources of a tag: its approval, its `featured` switch and its position in the picker.

use std::collections::BTreeMap;

use laravel::auth::Auth;
use laravel::db::Json;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::Value;

use crate::http::pages::{Seo, Visit, existing_country, seo};
use crate::http::url;
use crate::localization::{LOCALES, languages, trans, trans_with};
use crate::models::{Tag, User};
use crate::php::validate::{Rule, Validator};
use crate::tags;

/// `einundzwanzig.tag_icons`: the only icon names a tag may carry.
pub const ICONS: [&str; 52] = [
    "microphone",
    "presentation-chart-bar",
    "chat-bubble-left-right",
    "chat-bubble-oval-left-ellipsis",
    "users",
    "user-group",
    "film",
    "musical-note",
    "video-camera",
    "megaphone",
    "ticket",
    "calendar-days",
    "clock",
    "academic-cap",
    "rocket-launch",
    "book-open",
    "newspaper",
    "document-text",
    "puzzle-piece",
    "light-bulb",
    "trophy",
    "map-pin",
    "globe-europe-africa",
    "building-storefront",
    "building-library",
    "home",
    "truck",
    "shopping-bag",
    "circle-stack",
    "banknotes",
    "wallet",
    "currency-euro",
    "receipt-percent",
    "bolt",
    "key",
    "lock-closed",
    "shield-check",
    "eye-slash",
    "finger-print",
    "scale",
    "server",
    "cpu-chip",
    "code-bracket",
    "command-line",
    "wrench-screwdriver",
    "beaker",
    "fire",
    "heart",
    "hand-raised",
    "sparkles",
    "star",
    "tag",
];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PendingRow {
    id: i64,
    name: String,
    #[serde(rename = "type")]
    kind: Option<String>,
    icon: String,
    commitment: bool,
    names: BTreeMap<String, String>,
    descriptions: BTreeMap<String, String>,
    creator: Option<String>,
    created_at: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VocabularyRow {
    id: i64,
    name: String,
    #[serde(rename = "type")]
    kind: Option<String>,
    icon: String,
    featured: bool,
    order_column: Option<i32>,
    names: BTreeMap<String, String>,
    descriptions: BTreeMap<String, String>,
    copied_names: bool,
    commitment: bool,
    usage: u64,
    recent_usage: u64,
    event_share_percent: u64,
    too_broad: bool,
    too_rare: bool,
}

/// A button of the description's language switch: the flag is the first country the language
/// selector maps the language to.
#[derive(Serialize)]
struct SwitchLanguage {
    code: &'static str,
    name: &'static str,
    flag: Option<String>,
}

pub async fn index(auth: Auth<User>, request: Request) -> laravel::Result<Page> {
    let country = existing_country(&request).await?;
    editor(&auth).await?;
    let locale = crate::localization::locale();
    let usage = tags::UsageStats::load().await?;

    let pending = Tag::query()
        .filter(Tag::approved_at.is_null())
        .with(Tag::creator)
        .order_by(Tag::created_at)
        .get()
        .await?
        .iter()
        .map(|tag| PendingRow {
            id: tag.id,
            name: tag.display_name(&locale).to_owned(),
            kind: tag.kind.clone(),
            icon: tag.icon.clone(),
            commitment: tag.is_commitment,
            names: tag.name.0.clone(),
            descriptions: descriptions(tag),
            creator: (*tag.creator).as_ref().map(|creator| creator.name.clone()),
            created_at: tag.created_at.map(|at| at.to_string()),
        })
        .collect::<Vec<_>>();
    let vocabulary = Tag::query()
        .filter(Tag::approved_at.is_not_null())
        .order_by(Tag::order_column)
        .get()
        .await?
        .iter()
        .map(|tag| VocabularyRow {
            id: tag.id,
            name: tag.display_name(&locale).to_owned(),
            kind: tag.kind.clone(),
            icon: tag.icon.clone(),
            featured: tag.featured,
            order_column: tag.order_column,
            names: tag.name.0.clone(),
            descriptions: descriptions(tag),
            copied_names: copied_names(tag),
            commitment: tag.is_commitment,
            usage: usage.of(tag).total,
            recent_usage: usage.of(tag).recent,
            event_share_percent: usage.event_share_percent(tag),
            too_broad: usage.is_too_broad(tag),
            too_rare: usage.is_too_rare(tag),
        })
        .collect::<Vec<_>>();
    let visit = Visit::of(&request).await?;
    let reorder_status = request.session()?.get::<String>("reorder_status");

    Ok(inertia::render(
        "Tags/Moderation",
        props! {
            seo => Seo::new(&visit, seo::DEFAULT).await?,
            tab => if pending.is_empty() { "vocabulary" } else { "pending" },
            pending => pending,
            vocabulary => vocabulary,
            editLocale => tags::current_locale(),
            locales => LOCALES,
            languages => switch_languages(),
            totalEvents => usage.total_events(),
            icons => ICONS.to_vec(),
            reorderStatus => reorder_status,
            baseUrl => url::to(&format!("{country}/tags/moderation")),
        },
    ))
}

/// The locales that carry a description, as `getTranslation('description', $locale, false)` fills
/// the editor on `edit()` and on a language switch.
fn descriptions(tag: &Tag) -> BTreeMap<String, String> {
    tag.description
        .as_ref()
        .map(|descriptions| {
            descriptions
                .0
                .iter()
                .filter(|(_, text)| !crate::php::trim(text).is_empty())
                .map(|(locale, text)| (locale.clone(), text.clone()))
                .collect()
        })
        .unwrap_or_default()
}

/// `save()`: the names per locale (a blank one is forgotten), the icon, and the description in
/// the editor's `locale` only, the request's tag locale when it names none of the nine.
pub async fn update(auth: Auth<User>, tag: Tag, request: Request) -> laravel::Result<Redirect> {
    let back = back(&request).await?;
    editor(&auth).await?;
    let mut tag = tag;
    let input = crate::http::requests::input(&request);
    let names: BTreeMap<String, String> = LOCALES
        .iter()
        .map(|locale| {
            let typed = input
                .get("names")
                .and_then(|names| names.get(*locale))
                .and_then(Value::as_str)
                .unwrap_or_default();
            ((*locale).to_owned(), tags::squish(typed))
        })
        .collect();
    let mut checked = input.clone();
    checked.insert(
        "names".to_owned(),
        Value::Object(
            names
                .iter()
                .map(|(locale, name)| (locale.clone(), Value::from(name.as_str())))
                .collect(),
        ),
    );

    let mut validator = Validator::new(&checked);
    validator
        .check("icon", &[Rule::Required, Rule::String, Rule::In(&ICONS)])
        .await?;
    validator
        .check("description", &[Rule::Nullable, Rule::String, Rule::Max(280)])
        .await?;
    if names.values().all(String::is_empty) {
        validator.add(
            "names",
            trans("Mindestens eine Sprache muss einen Namen tragen.").await?,
        );
    }
    for locale in LOCALES {
        validator
            .check(
                &format!("names.{locale}"),
                &[Rule::Nullable, Rule::String, Rule::Min(2), Rule::Max(60)],
            )
            .await?;
    }
    validator.finish()?;

    let locale = input
        .get("locale")
        .and_then(Value::as_str)
        .filter(|locale| LOCALES.contains(locale))
        .map_or_else(tags::current_locale, str::to_owned);
    let mut descriptions = tag.description.clone().map(|json| json.0).unwrap_or_default();
    match input.get("description").and_then(Value::as_str).map(str::trim) {
        Some(text) if !text.is_empty() => descriptions.insert(locale, text.to_owned()),
        _ => descriptions.remove(&locale),
    };
    let names: BTreeMap<String, String> = names.into_iter().filter(|(_, name)| !name.is_empty()).collect();
    let mut slugs = tag.slug.0.clone();
    for (locale, name) in &names {
        if slugs.get(locale).is_none_or(String::is_empty) {
            slugs.insert(locale.clone(), crate::php::slug::slug(name));
        }
    }

    tag.update()
        .name(Json(names))
        .slug(Json(slugs))
        .icon(input.get("icon").and_then(Value::as_str).unwrap_or("tag").to_owned())
        .description(Some(Json(descriptions)))
        .await?;

    Ok(Redirect::to(back).with("status", trans("Gespeichert.").await?))
}

/// `reject()`: the suggestion is deleted, its taggings with it.
pub async fn destroy(auth: Auth<User>, tag: Tag, request: Request) -> laravel::Result<Redirect> {
    let back = back(&request).await?;
    editor(&auth).await?;
    tag.delete().await?;

    Ok(Redirect::to(back).with("status", trans("Tag abgelehnt und entfernt.").await?))
}

/// `approve()`.
pub mod approval {
    use super::*;

    pub async fn store(auth: Auth<User>, tag: Tag, request: Request) -> laravel::Result<Redirect> {
        let back = back(&request).await?;
        editor(&auth).await?;
        let mut tag = tag;
        tag.update().approved_at(Some(crate::php::date::stored_now()?)).await?;

        Ok(Redirect::to(back).with("status", trans("Tag freigegeben.").await?))
    }
}

/// `updatedFeatured()`: a tag joins the picker's resting list at its end, or leaves it; the
/// featured tags of its type are then numbered 1, 2, … as spatie's `setNewOrder`.
pub mod featured {
    use super::*;

    pub async fn update(auth: Auth<User>, tag: Tag, request: Request) -> laravel::Result<Redirect> {
        let back = back(&request).await?;
        editor(&auth).await?;
        let input = crate::http::requests::input(&request);
        let featured = crate::php::validate::integer(input.get("featured")) == Some(1);
        let mut tag = tag;
        let order_column = if featured {
            Some(Tag::query().max(Tag::order_column).await?.unwrap_or(0) + 1)
        } else {
            tag.order_column
        };
        tag.update().featured(featured).order_column(order_column).await?;
        let sequence = featured_sequence(tag.kind.as_deref()).await?;
        apply_sequence(&sequence).await?;

        let name = tag.display_name(&crate::localization::locale()).to_owned();
        let status = if featured {
            ":tag ist jetzt empfohlen."
        } else {
            ":tag ist nicht mehr empfohlen."
        };

        Ok(Redirect::to(back).with("reorder_status", trans_with(status, &[("tag", name.as_str())]).await?))
    }
}

/// `reorder($id, $position)`, which `moveUp` and `moveDown` call with the neighbouring index.
pub mod position {
    use super::*;

    pub async fn update(auth: Auth<User>, tag: Tag, request: Request) -> laravel::Result<Redirect> {
        let back = back(&request).await?;
        editor(&auth).await?;
        if !tag.featured {
            return Ok(Redirect::to(back));
        }
        let input = crate::http::requests::input(&request);
        let mut ids: Vec<i64> = featured_sequence(tag.kind.as_deref())
            .await?
            .into_iter()
            .filter(|id| *id != tag.id)
            .collect();
        let position = crate::php::validate::integer(input.get("position"))
            .unwrap_or(0)
            .clamp(0, ids.len() as i64) as usize;
        ids.insert(position, tag.id);
        apply_sequence(&ids).await?;

        let name = tag.display_name(&crate::localization::locale()).to_owned();
        let status = trans_with(
            ":tag steht jetzt an Position :position von :total.",
            &[
                ("tag", name.as_str()),
                ("position", &(position + 1).to_string()),
                ("total", &ids.len().to_string()),
            ],
        )
        .await?;

        Ok(Redirect::to(back).with("reorder_status", status))
    }
}

/// The approved, featured tags of one type (or of none), in `order_column` order.
async fn featured_sequence(kind: Option<&str>) -> laravel::Result<Vec<i64>> {
    let mut query = Tag::query().filter(Tag::approved_at.is_not_null() & Tag::featured.eq(true));
    query = match kind {
        Some(kind) => query.filter(Tag::kind.eq(kind)),
        None => query.filter(Tag::kind.is_null()),
    };

    Ok(query
        .order_by(Tag::order_column)
        .get()
        .await?
        .iter()
        .map(|tag| tag.id)
        .collect())
}

/// spatie's `setNewOrder($ids)`: `order_column` 1, 2, … in the given order.
async fn apply_sequence(ids: &[i64]) -> laravel::Result<()> {
    for (index, id) in ids.iter().enumerate() {
        Tag::query()
            .filter(Tag::id.eq(*id))
            .update()
            .order_column(Some(index as i32 + 1))
            .await?;
    }
    Ok(())
}

/// `looksLikeCopiedNames`: a runtime tag from before `source_locale` existed, carrying one string
/// in all nine locales.
fn copied_names(tag: &Tag) -> bool {
    if tag.created_by.is_none() || tag.source_locale.is_some() {
        return false;
    }
    let names: Vec<&String> = LOCALES
        .iter()
        .filter_map(|locale| tag.name.get(*locale))
        .filter(|name| !name.is_empty())
        .collect();

    names.len() == LOCALES.len() && names.iter().all(|name| *name == names[0])
}

/// `TagEditorGate` in `mount()` and in every action's policy check. A guest is refused like any
/// other non-editor: the PHP page has no `auth` middleware that would send them to the login.
/// `abort_unless(…, 403)` carries no message, so a JSON client reads `{"message":""}`, not the
/// reason phrase; the error page shows its help line for an empty message all the same.
async fn editor(auth: &Auth<User>) -> laravel::Result<()> {
    if auth.user().await?.as_ref().is_some_and(tags::is_editor) {
        Ok(())
    } else {
        Err(laravel::abort_with(403, ""))
    }
}

/// The tag locales, each with the flag of the first country `lang-country` maps it to.
fn switch_languages() -> Vec<SwitchLanguage> {
    LOCALES
        .iter()
        .map(|code| {
            let language = languages::find(code);
            let country = language
                .and_then(|language| language.countries.first())
                .and_then(|variant| variant.split_once('-'))
                .map(|(_, country)| country.to_lowercase());
            SwitchLanguage {
                code,
                name: language.map_or("", |language| language.name),
                flag: country.map(|country| url::to(&format!("vendor/blade-flags/country-{country}.svg"))),
            }
        })
        .collect()
}

async fn back(request: &Request) -> laravel::Result<String> {
    Ok(url::to(&format!(
        "{}/tags/moderation",
        existing_country(request).await?
    )))
}
