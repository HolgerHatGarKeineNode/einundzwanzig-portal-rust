//! The PHP app's `StoreCourseRequest` and `UpdateCourseRequest`, and the rules of the
//! `courses.create` and `courses.edit` Livewire forms, which add the logo.

use laravel::http::UploadedFile;
use serde_json::{Map, Value};

use crate::localization::{trans, trans_with};
use crate::models::Lecturer;
use crate::php::validate::{self, Rule, Validator};

/// Which of the three rule sets a write runs.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Rules {
    /// `StoreCourseRequest`.
    ApiStore,
    /// `UpdateCourseRequest`: every rule behind `sometimes`.
    ApiUpdate,
    /// `courses.create::createCourse` and `courses.edit::updateCourse`.
    Form,
}

/// The columns a write sets: each `Some` when the validated input has the field.
#[derive(Clone, Default)]
pub struct CourseFields {
    pub name: Option<String>,
    pub lecturer_id: Option<i64>,
    pub description: Option<Option<String>>,
}

/// Sets each column of `CourseFields` that the request has on a create or update builder.
macro_rules! set_course_fields {
    ($builder:expr, $fields:expr) => {{
        let fields: &$crate::http::requests::course::CourseFields = $fields;
        let mut builder = $builder;
        if let Some(name) = fields.name.clone() {
            builder = builder.name(name);
        }
        if let Some(lecturer_id) = fields.lecturer_id {
            builder = builder.lecturer_id(lecturer_id);
        }
        if let Some(description) = fields.description.clone() {
            builder = builder.description(description);
        }
        builder
    }};
}
pub(crate) use set_course_fields;

/// The rules of `rules`, in their order; a form's `logo` upload is checked last.
pub async fn validate(
    input: &Map<String, Value>,
    rules: Rules,
    logo: Option<&UploadedFile>,
) -> laravel::Result<CourseFields> {
    use Rule::*;

    let mut validator = Validator::new(input);
    let partial: &[Rule] = if rules == Rules::ApiUpdate { &[Sometimes] } else { &[] };
    let with = |list: &[Rule<'static>]| [partial, list].concat();
    let api = rules != Rules::Form;

    validator.check("name", &with(&[Required, String, Max(255)])).await?;
    let lecturer: &[Rule] = if api { &[Required, Integer] } else { &[Required] };
    // `sometimes` skips an absent key, and `exists` with it.
    if validator.check("lecturer_id", &with(lecturer)).await? && input.contains_key("lecturer_id") {
        lecturer_exists(&mut validator, input.get("lecturer_id"), api).await?;
    }
    validator.check("description", &with(&[Nullable, String])).await?;
    if !api {
        super::upload::validate(&mut validator, "logo", logo, false).await?;
    }
    validator.finish()?;

    let text = |key: &str| input.get(key).map(|value| value.as_str().map(str::to_owned));
    Ok(CourseFields {
        name: input.get("name").and_then(Value::as_str).map(str::to_owned),
        lecturer_id: validate::integer(input.get("lecturer_id")),
        description: text("description"),
    })
}

/// `exists:lecturers,id`, with the API's own message. A form key that isn't a whole number makes
/// Postgres fail the query, which the PHP app answers with a `500`; here it fails the rule.
async fn lecturer_exists(validator: &mut Validator<'_>, value: Option<&Value>, api: bool) -> laravel::Result<()> {
    let found = match validate::integer(value) {
        Some(id) => Lecturer::find(id).await?.is_some(),
        None => false,
    };
    if found {
        return Ok(());
    }

    let message = if api {
        trans("Der angegebene Referent existiert nicht.").await?
    } else {
        let attribute = validate::attribute_name("lecturer_id").await?;
        trans_with("validation.exists", &[("attribute", &attribute)]).await?
    };
    validator.add("lecturer_id", message);

    Ok(())
}
