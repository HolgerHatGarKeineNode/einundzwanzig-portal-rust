//! The PHP app's `StoreMeetupRequest` and `UpdateMeetupRequest`, and the rules of the
//! `meetups.create` and `meetups.edit` Livewire forms, which differ from them in places.

use std::sync::LazyLock;

use laravel::db;
use laravel::http::UploadedFile;
use laravel::str::Str;
use regex::Regex;
use serde_json::{Map, Value};

use crate::localization::{trans, trans_with};
use crate::models::{City, Meetup, MeetupSlugRedirect};
use crate::php::validate::{self, Rule, Validator};

/// Which of the four rule sets a write runs.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Rules {
    /// `StoreMeetupRequest`.
    ApiStore,
    /// `UpdateMeetupRequest`: every rule behind `sometimes`, the name unique but for this meetup.
    ApiUpdate(i64),
    /// `meetups.create::createMeetup`.
    FormCreate,
    /// `meetups.edit::updateMeetup`.
    FormUpdate(i64),
}

impl Rules {
    fn ignored(self) -> Option<i64> {
        match self {
            Rules::ApiUpdate(id) | Rules::FormUpdate(id) => Some(id),
            Rules::ApiStore | Rules::FormCreate => None,
        }
    }

    fn is_api(self) -> bool {
        matches!(self, Rules::ApiStore | Rules::ApiUpdate(_))
    }
}

/// The columns a write sets: each `Some` when the validated input has the field.
#[derive(Clone, Default)]
pub struct MeetupFields {
    pub name: Option<String>,
    pub slug: Option<String>,
    pub city_id: Option<i64>,
    pub intro: Option<Option<String>>,
    pub telegram_link: Option<Option<String>>,
    pub webpage: Option<Option<String>>,
    pub twitter_username: Option<Option<String>>,
    pub matrix_group: Option<Option<String>>,
    pub nostr: Option<Option<String>>,
    pub simplex: Option<Option<String>>,
    pub signal: Option<Option<String>>,
    pub community: Option<Option<String>>,
    pub github_data: Option<Option<Value>>,
    pub visible_on_map: Option<bool>,
    pub rsvp_enabled: Option<bool>,
    pub attendees_public: Option<bool>,
    pub nostr_publishing_enabled: Option<bool>,
}

/// Sets each column of `MeetupFields` that the request has on a create or update builder.
macro_rules! set_meetup_fields {
    ($builder:expr, $fields:expr) => {{
        let fields: &$crate::http::requests::meetup::MeetupFields = $fields;
        let mut builder = $builder;
        set_meetup_fields!(@each builder, fields, name, slug, city_id, intro, telegram_link, webpage, twitter_username,
            matrix_group, nostr, simplex, signal, community, github_data, visible_on_map, rsvp_enabled,
            attendees_public, nostr_publishing_enabled);
        builder
    }};
    (@each $builder:ident, $fields:ident, $($column:ident),+) => {
        $(if let Some(value) = $fields.$column.clone() {
            $builder = $builder.$column(value);
        })+
    };
}
pub(crate) use set_meetup_fields;

/// The rules of `rules`, in their order; a form's `logo` upload is checked last.
pub async fn validate(
    input: &Map<String, Value>,
    rules: Rules,
    logo: Option<&UploadedFile>,
) -> laravel::Result<MeetupFields> {
    use Rule::*;

    let mut validator = Validator::new(input);
    let partial: &[Rule] = if matches!(rules, Rules::ApiUpdate(_)) {
        &[Sometimes]
    } else {
        &[]
    };
    let with = |list: &[Rule<'static>]| [partial, list].concat();
    let form = !rules.is_api();

    if validator.check("name", &with(&[Required, String, Max(255)])).await?
        || input.get("name").is_some_and(Value::is_string)
    {
        unique_name(&mut validator, input.get("name"), rules.ignored()).await?;
    }
    if let Rules::FormUpdate(id) = rules
        && input.contains_key("slug")
    {
        check_slug(&mut validator, input, id).await?;
    }

    let city_rules: &[Rule] = match rules {
        Rules::ApiStore | Rules::ApiUpdate(_) => &[Required, Integer],
        Rules::FormCreate => &[Required],
        Rules::FormUpdate(_) => &[Nullable],
    };
    validator.check("city_id", &with(city_rules)).await?;
    city_exists(&mut validator, input, rules).await?;

    validator.check("intro", &with(&[Nullable, String])).await?;
    validator
        .check("telegram_link", &with(&[Nullable, Url, Max(2048)]))
        .await?;
    validator.check("webpage", &with(&[Nullable, Url, Max(2048)])).await?;
    validator
        .check("twitter_username", &with(&[Nullable, String, Max(255)]))
        .await?;
    validator
        .check("matrix_group", &with(&[Nullable, String, Max(255)]))
        .await?;
    let nostr: &[Rule] = if form {
        &[Nullable, String, Max(255)]
    } else {
        &[Nullable, String]
    };
    validator.check("nostr", &with(nostr)).await?;
    validator.check("simplex", &with(&[Nullable, String])).await?;
    validator.check("signal", &with(&[Nullable, String, Max(510)])).await?;
    let community: &[Rule] = if form {
        &[Required, String, Max(255)]
    } else {
        &[Nullable, String, Max(255)]
    };
    validator.check("community", &with(community)).await?;
    if matches!(rules, Rules::FormUpdate(_)) {
        let json = input.get("github_data");
        if json.is_some_and(|value| !value.is_null()) && parsed_json(json).is_none() {
            let attribute = validate::attribute_name("github_data").await?;
            validator.add(
                "github_data",
                trans_with("validation.json", &[("attribute", &attribute)]).await?,
            );
        }
    }
    let flags: &[&str] = match rules {
        Rules::FormCreate => &["visible_on_map"],
        _ => &[
            "visible_on_map",
            "rsvp_enabled",
            "attendees_public",
            "nostr_publishing_enabled",
        ],
    };
    for flag in flags {
        validator.check(flag, &with(&[Boolean])).await?;
    }
    if form {
        super::upload::validate(&mut validator, "logo", logo, false).await?;
    }
    validator.finish()?;

    Ok(fields(input, rules, flags))
}

/// `UniqueMeetupName`: another meetup's name equal to this one, ignoring case and spacing.
async fn unique_name(validator: &mut Validator<'_>, name: Option<&Value>, ignored: Option<i64>) -> laravel::Result<()> {
    let Some(name) = name.and_then(Value::as_str) else {
        return Ok(());
    };
    let wanted = name.squish().to_lowercase();
    if wanted.is_empty() {
        return Ok(());
    }

    let taken = Meetup::query()
        .filter(db::raw!("lower(name) = {wanted}"))
        .when(ignored.is_some(), |query| {
            query.filter(Meetup::id.ne(ignored.unwrap_or_default()))
        })
        .first()
        .await?;
    if let Some(taken) = taken {
        let message = trans_with(
            "Es gibt bereits ein Meetup mit diesem Namen: :name. Gross- und Kleinschreibung zaehlt dabei nicht.",
            &[("name", &taken.name)],
        )
        .await?;
        validator.add("name", message);
    }

    Ok(())
}

/// `updatedSlug()`: the slug the form posts, as `Str::slug` turns it; `None` while it is the
/// meetup's slug. `slugRules()` leaves that one unchecked, as a slug from before issue #167 may
/// fail today's format and must not lock its leaders out of saving anything else.
pub fn changed_slug(input: &Map<String, Value>, current: &str) -> Option<String> {
    let typed = input.get("slug")?.as_str().unwrap_or_default();
    if typed == current {
        return None;
    }
    let slug = crate::php::slug::slug(typed);

    (slug != current).then_some(slug)
}

/// `slugRules()` of a changed slug: `required|string|max:255` and `UniqueMeetupSlug`.
pub async fn check_slug(
    validator: &mut Validator<'_>,
    input: &Map<String, Value>,
    meetup_id: i64,
) -> laravel::Result<()> {
    use Rule::*;

    validator.check("slug", &[Required, String, Max(255)]).await?;
    if let Some(slug) = input
        .get("slug")
        .and_then(Value::as_str)
        .filter(|slug| !slug.is_empty())
    {
        unique_slug(validator, slug, meetup_id).await?;
    }

    Ok(())
}

/// `UniqueMeetupSlug`: the URL format, no portal route, and no other meetup's slug, now or before.
async fn unique_slug(validator: &mut Validator<'_>, slug: &str, meetup_id: i64) -> laravel::Result<()> {
    static PATTERN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new("^[a-z0-9]+(?:-[a-z0-9]+)*$").expect("valid pattern"));
    const RESERVED: [&str; 1] = ["meetup-events"];

    let message = if !PATTERN.is_match(slug) {
        trans("Nur Kleinbuchstaben (a–z), Ziffern und einzelne Bindestriche, ohne Bindestrich am Anfang oder Ende.")
            .await?
    } else if RESERVED.contains(&slug) {
        trans("Diese Adresse ist für das Portal reserviert.").await?
    } else if let Some(current) = Meetup::query()
        .filter(Meetup::slug.eq(slug) & Meetup::id.ne(meetup_id))
        .first()
        .await?
    {
        trans_with(
            "Diese Adresse gehört bereits zum Meetup :name.",
            &[("name", &current.name)],
        )
        .await?
    } else if let Some(retired) = MeetupSlugRedirect::query()
        .filter(MeetupSlugRedirect::slug.eq(slug) & MeetupSlugRedirect::meetup_id.ne(meetup_id))
        .first()
        .await?
    {
        let name = Meetup::find(retired.meetup_id).await?.map(|meetup| meetup.name);
        trans_with(
            "Diese Adresse hat früher das Meetup :name verwendet und leitet noch dorthin weiter.",
            &[("name", name.as_deref().unwrap_or("?"))],
        )
        .await?
    } else {
        return Ok(());
    };
    validator.add("slug", message);

    Ok(())
}

/// `exists:cities,id`, with the API's own message. A key that isn't a whole number makes Postgres
/// fail the query, which the PHP app answers with a `500`; here it fails the rule.
async fn city_exists(validator: &mut Validator<'_>, input: &Map<String, Value>, rules: Rules) -> laravel::Result<()> {
    let value = input.get("city_id");
    if value.is_none_or(Value::is_null) {
        return Ok(());
    }
    let found = match validate::integer(value) {
        Some(id) => City::find(id).await?.is_some(),
        None => rules.is_api(),
    };
    if found {
        return Ok(());
    }

    let message = if rules.is_api() {
        trans("Die angegebene Stadt existiert nicht.").await?
    } else {
        let attribute = validate::attribute_name("city_id").await?;
        trans_with("validation.exists", &[("attribute", &attribute)]).await?
    };
    validator.add("city_id", message);

    Ok(())
}

/// The validated input as column values: `validated()` holds only the fields the rules name.
fn fields(input: &Map<String, Value>, rules: Rules, flags: &[&str]) -> MeetupFields {
    let text = |key: &str| input.get(key).map(|value| value.as_str().map(str::to_owned));
    let flag = |key: &str| {
        flags
            .contains(&key)
            .then(|| input.get(key).and_then(flag_value))
            .flatten()
    };

    MeetupFields {
        name: input.get("name").and_then(Value::as_str).map(str::to_owned),
        slug: matches!(rules, Rules::FormUpdate(_))
            .then(|| input.get("slug").and_then(Value::as_str).map(str::to_owned))
            .flatten(),
        city_id: validate::integer(input.get("city_id")),
        intro: text("intro"),
        telegram_link: text("telegram_link"),
        webpage: text("webpage"),
        twitter_username: text("twitter_username"),
        matrix_group: text("matrix_group"),
        nostr: text("nostr"),
        simplex: text("simplex"),
        signal: text("signal"),
        community: text("community"),
        github_data: matches!(rules, Rules::FormUpdate(_))
            .then(|| sanitize_github_data(parsed_json(input.get("github_data")))),
        visible_on_map: flag("visible_on_map"),
        rsvp_enabled: flag("rsvp_enabled"),
        attendees_public: flag("attendees_public"),
        nostr_publishing_enabled: flag("nostr_publishing_enabled"),
    }
}

/// The `boolean` cast of a value the `boolean` rule accepted.
fn flag_value(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(flag) => Some(*flag),
        Value::Number(number) => number.as_i64().map(|number| number != 0),
        Value::String(text) => Some(text == "1"),
        _ => None,
    }
}

/// The `json` rule's view of a value: a string that decodes.
fn parsed_json(value: Option<&Value>) -> Option<Value> {
    serde_json::from_str(value?.as_str()?).ok()
}

/// `meetups.edit::sanitizeGithubData`: only `top`, `left` (as strings) and a `state` of at most 64
/// characters survive; nothing left is `null`.
fn sanitize_github_data(decoded: Option<Value>) -> Option<Value> {
    let Some(Value::Object(decoded)) = decoded else {
        return None;
    };

    let mut clean = Map::new();
    for key in ["top", "left"] {
        match decoded.get(key) {
            Some(Value::String(text)) => {
                clean.insert(key.into(), text.clone().into());
            }
            Some(Value::Number(number)) => {
                clean.insert(key.into(), number.to_string().into());
            }
            _ => {}
        }
    }
    if let Some(Value::String(state)) = decoded.get("state") {
        clean.insert("state".into(), state.chars().take(64).collect::<String>().into());
    }

    (!clean.is_empty()).then_some(Value::Object(clean))
}
