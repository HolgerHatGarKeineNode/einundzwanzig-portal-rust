//! The PHP app's `StoreLecturerRequest` and `UpdateLecturerRequest`, and the rules of the
//! `lecturers.create` and `lecturers.edit` Livewire forms, which add a unique name and the avatar.

use laravel::db::{self, col};
use laravel::http::UploadedFile;
use serde_json::{Map, Value};

use crate::localization::{trans, trans_with};
use crate::models::Lecturer;
use crate::php::validate::{self, Rule, Validator};

/// Which of the three rule sets a write runs.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Rules {
    /// `StoreLecturerRequest`.
    ApiStore,
    /// `UpdateLecturerRequest`: every rule behind `sometimes`.
    ApiUpdate,
    /// `lecturers.create::createLecturer` and, ignoring the lecturer itself, `lecturers.edit::updateLecturer`.
    Form(Option<i64>),
}

/// The columns a write sets: each `Some` when the validated input has the field.
#[derive(Clone, Default)]
pub struct LecturerFields {
    pub name: Option<String>,
    pub subtitle: Option<Option<String>>,
    pub intro: Option<Option<String>>,
    pub description: Option<Option<String>>,
    pub active: Option<bool>,
    pub website: Option<Option<String>>,
    pub twitter_username: Option<Option<String>>,
    pub nostr: Option<Option<String>>,
    pub lightning_address: Option<Option<String>>,
    pub lnurl: Option<Option<String>>,
    pub node_id: Option<Option<String>>,
    pub paynym: Option<Option<String>>,
    /// `team_id` passed validation, but the `lecturers` table has no such column.
    pub team_id: bool,
}

/// Sets each column of `LecturerFields` that the request has on a create or update builder.
macro_rules! set_lecturer_fields {
    ($builder:expr, $fields:expr) => {{
        let fields: &$crate::http::requests::lecturer::LecturerFields = $fields;
        let mut builder = $builder;
        set_lecturer_fields!(@each builder, fields, name, subtitle, intro, description, active, website,
            twitter_username, nostr, lightning_address, lnurl, node_id, paynym);
        builder
    }};
    (@each $builder:ident, $fields:ident, $($column:ident),+) => {
        $(if let Some(value) = $fields.$column.clone() {
            $builder = $builder.$column(value);
        })+
    };
}
pub(crate) use set_lecturer_fields;

/// The rules of `rules`, in their order; a form's `avatar` upload is checked last.
pub async fn validate(
    input: &Map<String, Value>,
    rules: Rules,
    avatar: Option<&UploadedFile>,
) -> laravel::Result<LecturerFields> {
    use Rule::*;

    let mut validator = Validator::new(input);
    let partial: &[Rule] = if rules == Rules::ApiUpdate { &[Sometimes] } else { &[] };
    let with = |list: &[Rule<'static>]| [partial, list].concat();

    if validator.check("name", &with(&[Required, String, Max(255)])).await?
        && let Rules::Form(ignored) = rules
    {
        unique_name(&mut validator, input.get("name"), ignored).await?;
    }
    for field in ["subtitle", "intro", "description"] {
        validator.check(field, &with(&[Nullable, String])).await?;
    }
    validator.check("active", &with(&[Boolean])).await?;
    // The forms kept the old limit; the API took the 2048 of its widened column.
    let url_max = if matches!(rules, Rules::Form(_)) { 255 } else { 2048 };
    validator
        .check("website", &with(&[Nullable, Url, Max(url_max)]))
        .await?;
    validator
        .check("twitter_username", &with(&[Nullable, String, Max(255)]))
        .await?;
    validator.check("nostr", &with(&[Nullable, String, Max(255)])).await?;
    let lightning: &[Rule] = if matches!(rules, Rules::Form(_)) {
        &[Nullable, String]
    } else {
        &[Nullable, String, Max(255)]
    };
    validator.check("lightning_address", &with(lightning)).await?;
    validator.check("lnurl", &with(&[Nullable, String])).await?;
    validator.check("node_id", &with(&[Nullable, String, Max(255)])).await?;
    validator.check("paynym", &with(&[Nullable, String])).await?;
    let team_checked = match rules {
        Rules::Form(_) => false,
        Rules::ApiStore | Rules::ApiUpdate => {
            let passed = validator.check("team_id", &with(&[Nullable, Integer])).await?;
            if passed {
                team_exists(&mut validator, input.get("team_id")).await?;
            }
            true
        }
    };
    if matches!(rules, Rules::Form(_)) {
        super::upload::validate(&mut validator, "avatar", avatar, false).await?;
    }
    validator.finish()?;

    Ok(fields(input, team_checked))
}

/// `unique:lecturers,name`: an exact, case-sensitive match, as Postgres compares.
async fn unique_name(validator: &mut Validator<'_>, name: Option<&Value>, ignored: Option<i64>) -> laravel::Result<()> {
    let Some(name) = name.and_then(Value::as_str) else {
        return Ok(());
    };
    let taken = Lecturer::query()
        .filter(Lecturer::name.eq(name))
        .when_some(ignored, |query, id| query.filter(Lecturer::id.ne(id)))
        .exists()
        .await?;
    if taken {
        let attribute = validate::attribute_name("name").await?;
        validator.add(
            "name",
            trans_with("validation.unique", &[("attribute", &attribute)]).await?,
        );
    }

    Ok(())
}

/// `exists:teams,id` with the API's own message. A key that isn't a whole number failed `integer`
/// before this runs.
async fn team_exists(validator: &mut Validator<'_>, value: Option<&Value>) -> laravel::Result<()> {
    let Some(id) = validate::integer(value.filter(|value| !value.is_null())) else {
        return Ok(());
    };
    if !db::table("teams").filter(col("id").eq(id)).exists().await? {
        validator.add("team_id", trans("Das angegebene Team existiert nicht.").await?);
    }

    Ok(())
}

/// The validated input as column values: `validated()` holds only the fields the rules name.
fn fields(input: &Map<String, Value>, team_checked: bool) -> LecturerFields {
    let text = |key: &str| input.get(key).map(|value| value.as_str().map(str::to_owned));

    LecturerFields {
        name: input.get("name").and_then(Value::as_str).map(str::to_owned),
        subtitle: text("subtitle"),
        intro: text("intro"),
        description: text("description"),
        active: input.get("active").and_then(flag_value),
        website: text("website"),
        twitter_username: text("twitter_username"),
        nostr: text("nostr"),
        lightning_address: text("lightning_address"),
        lnurl: text("lnurl"),
        node_id: text("node_id"),
        paynym: text("paynym"),
        team_id: team_checked && input.contains_key("team_id"),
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
