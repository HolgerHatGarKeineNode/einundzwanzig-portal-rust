//! The PHP app's tag vocabulary rules: `config('einundzwanzig.tag_*')`, `TagEditorGate`,
//! `TagLocales`, the picker's options and inline creation, and `TagUsageStats`.

use std::collections::{BTreeMap, HashMap};

use laravel::db::{self, Json};
use laravel::model::Model;
use laravel::time::{Dates, Timestamp, ToSpan};
use serde::Serialize;

use crate::config::localization::Localization;
use crate::localization::LOCALES;
use crate::models::{Course, CourseEvent, Episode, LibraryItem, MeetupEvent, SelfHostedService, Tag, User};

/// `einundzwanzig.tags.require_approval`, `false` in the PHP config since issue #143: every
/// signed-in user creates tags outright and every tag is selectable.
pub const REQUIRE_APPROVAL: bool = false;

/// `einundzwanzig.tag_editors`: who reaches the moderation screen.
const EDITORS: [&str; 8] = [
    "npub1pt0kw36ue3w2g4haxq3wgm6a2fhtptmzsjlc2j2vphtcgle72qesgpjyc6",
    "npub1gvqkjccl9urg93svaw60jqkk3ux8r3ycl5t3rlvc9uzjeu0agfuss8x8qy",
    "npub10t8npnmqhpwx9w8k232kess7gqtdlr6kqjemdzf8jnughwqd0gwsez0924",
    "npub1r8343wqpra05l3jnc4jud4xz7vlnyeslf7gfsty7ahpf92rhfmpsmqwym8",
    "npub17fqtu2mgf7zueq2kdusgzwr2lqwhgfl2scjsez77ddag2qx8vxaq3vnr8y",
    "npub1v4lgwjv7qfn3t7qjscpsgz9vqvspf6hecdp2ckgp0dz89uqn5slsgrhw3p",
    "npub14r770s5wrqpm8jmzur5arnm9aum9x0wasaxwczael54xhjggl7ws5lygc6",
    // iBobik, the Czech community's tag editor (issue #149), not a board member.
    "npub1axq2gs86umcggn6w4sfft9l07l35kp3nm0gj7y7necx3xhwegehse6hyk6",
];

/// `einundzwanzig.tag_groups`: tags of which two picked together are usually a mistake, matched
/// by their German name. The picker hints at such a pick and never refuses it.
const GROUPS: [(&str, &[&str]); 2] = [
    ("format", &["Vortrag", "Stammtisch"]),
    ("niveau", &["Einsteiger", "Mittelstufe", "Fortgeschrittene"]),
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
    /// `displayDescription()`, empty when the tag has a description in no locale.
    description: String,
    /// The locale the description comes from when the reader's own has none.
    description_substituted_locale: Option<String>,
    /// `is_commitment`: the tag is a promise to visitors, not a label.
    commitment: bool,
    /// The `GROUPS` the tag belongs to, for the hint at two picks of one group.
    groups: Vec<&'static str>,
    /// `showsFamilyHint`: picking it asks what is there for children.
    family_hint: bool,
}

impl PickerOption {
    fn of(tag: &Tag, locale: &str) -> Self {
        let display = tag.display_locale(locale);
        let description_locale = tag.display_description_locale(locale);
        let german = tag.name.get("de").map(String::as_str);
        Self {
            id: tag.id,
            name: tag.display_name(locale).to_owned(),
            featured: tag.featured,
            pending: REQUIRE_APPROVAL && tag.approved_at.is_none(),
            substituted_locale: display.filter(|display| *display != locale).map(str::to_owned),
            aliases: aliases(tag),
            description: tag.display_description(locale).to_owned(),
            description_substituted_locale: description_locale
                .filter(|described| *described != locale)
                .map(str::to_owned),
            commitment: tag.is_commitment,
            groups: GROUPS
                .iter()
                .filter(|(_, members)| german.is_some_and(|german| members.contains(&german)))
                .map(|(group, _)| *group)
                .collect(),
            family_hint: tag.is_commitment && german == Some("Familien"),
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

/// `TagUsageStats`: how often each tag is used and whether that number is remarkable, for the
/// moderation screen's badges. The thresholds are display judgements that feed nothing else.
pub struct UsageStats {
    usage: HashMap<i64, Usage>,
    total_events: u64,
}

#[derive(Clone, Copy, Default)]
pub struct Usage {
    /// Taggings across every taggable type.
    pub total: u64,
    events: u64,
    /// Taggings whose model was created inside the last twelve months.
    pub recent: u64,
}

impl UsageStats {
    const TOO_BROAD_RATIO: f64 = 0.80;
    const TOO_BROAD_MIN_EVENTS: u64 = 5;
    const TOO_RARE_MAX_RECENT: u64 = 1;

    /// The pivot carries no timestamps, so a tagging is recent when the model it hangs on is; one
    /// whose model cannot be resolved counts as old.
    pub async fn load() -> laravel::Result<Self> {
        let cutoff = twelve_months_ago();
        let taggings: Vec<(i64, String, i64)> = db::table("taggables")
            .select(["tag_id", "taggable_type", "taggable_id"])
            .get()
            .await?;

        let mut created: HashMap<String, HashMap<i64, Option<Timestamp>>> = HashMap::new();
        let mut usage: HashMap<i64, Usage> = HashMap::new();
        for (tag_id, kind, id) in taggings {
            if !created.contains_key(&kind) {
                created.insert(kind.clone(), created_at(&kind).await?);
            }
            let entry = usage.entry(tag_id).or_default();
            entry.total += 1;
            if kind == MeetupEvent::META.morph {
                entry.events += 1;
            }
            if created[&kind]
                .get(&id)
                .copied()
                .flatten()
                .is_some_and(|at| at >= cutoff)
            {
                entry.recent += 1;
            }
        }

        Ok(Self {
            usage,
            total_events: MeetupEvent::query().count().await?,
        })
    }

    pub fn of(&self, tag: &Tag) -> Usage {
        self.usage.get(&tag.id).copied().unwrap_or_default()
    }

    /// Strictly more than 80 % of all meetup events, and only from five events on.
    pub fn is_too_broad(&self, tag: &Tag) -> bool {
        if tag.kind.as_deref() != Some("meetup_event") || self.total_events < Self::TOO_BROAD_MIN_EVENTS {
            return false;
        }

        self.of(tag).events as f64 > Self::TOO_BROAD_RATIO * self.total_events as f64
    }

    /// Used at all, but at most once in the last twelve months: an unused tag is a plan.
    pub fn is_too_rare(&self, tag: &Tag) -> bool {
        let usage = self.of(tag);

        usage.total > 0 && usage.recent <= Self::TOO_RARE_MAX_RECENT
    }

    pub fn event_share_percent(&self, tag: &Tag) -> u64 {
        if self.total_events == 0 {
            return 0;
        }

        (100.0 * self.of(tag).events as f64 / self.total_events as f64).round() as u64
    }

    pub fn total_events(&self) -> u64 {
        self.total_events
    }
}

/// Carbon's `now()->subMonths(12)`, which overflows: twelve months before 29 February is 1 March.
pub(crate) fn twelve_months_ago() -> Timestamp {
    let now = laravel::now();
    let before = now.minus(12.months());
    if now.month() == 2 && now.day() == 29 {
        return before.plus(1.day()).timestamp();
    }

    before.timestamp()
}

/// The `created_at` of every row of a taggable model, by id; nothing for another type.
async fn created_at(kind: &str) -> laravel::Result<HashMap<i64, Option<Timestamp>>> {
    let tables = [
        (Course::META.morph, Course::META.table),
        (CourseEvent::META.morph, CourseEvent::META.table),
        (Episode::META.morph, Episode::META.table),
        (LibraryItem::META.morph, LibraryItem::META.table),
        (MeetupEvent::META.morph, MeetupEvent::META.table),
        (SelfHostedService::META.morph, SelfHostedService::META.table),
    ];
    let Some((_, table)) = tables.into_iter().find(|(morph, _)| *morph == kind) else {
        return Ok(HashMap::new());
    };

    Ok(db::table(table)
        .select(["id", "created_at"])
        .get::<(i64, Option<Timestamp>)>()
        .await?
        .into_iter()
        .collect())
}

#[cfg(test)]
mod tests {
    use super::EDITORS;

    #[test]
    fn every_tag_editor_is_a_bech32_npub() {
        for npub in EDITORS {
            assert!(npub.starts_with("npub1") && npub.len() == 63, "{npub}");
        }
    }
}
