//! `CreateCourseTool` and `UpdateCourseTool`. Both validate inline, with Laravel's default
//! messages, and answer with the course's `toArray()` rather than its resource.

use serde_json::Value;

use super::resolve::{self, Scope};
use super::{Args, Outcome, ToolError, error};
use crate::http::handlers::courses;
use crate::http::requests::course::CourseFields;
use crate::mcp::records;
use crate::models::{Course, CoursePolicy, Lecturer, User};
use crate::php::validate::{Rule, Validator};

pub async fn create(mut args: Args, user: &User) -> Result<Outcome, ToolError> {
    if !CoursePolicy::create(user) {
        return error("Nicht berechtigt, einen Kurs anzulegen.");
    }
    if let Some(message) = resolve::merge_foreign_key(
        &mut args,
        "lecturer",
        "lecturer_id",
        &Scope::all("lecturers"),
        "Referenten",
        true,
    )
    .await?
    {
        return error(message);
    }
    let fields = validate(&args, false).await?;
    let course = courses::create(&fields, user).await?;

    super::json(records::fresh("course", course.id).await?)
}

pub async fn update(mut args: Args, user: &User) -> Result<Outcome, ToolError> {
    let id = match resolve::owned_by_name(&args, "courses", user, "Kurse", "course").await? {
        Ok(id) => id,
        Err(message) => return error(message),
    };
    let mut course = Course::find(id).await?.ok_or(ToolError::Internal)?;
    if !user.owns(course.created_by).await? {
        return error("Nur der Ersteller des Kurses oder ein Super-Admin darf ihn ändern.");
    }
    if let Some(message) = resolve::merge_foreign_key(
        &mut args,
        "lecturer",
        "lecturer_id",
        &Scope::all("lecturers"),
        "Referenten",
        false,
    )
    .await?
    {
        return error(message);
    }
    let fields = validate(&args, true).await?;
    courses::save(&mut course, &fields, user).await?;

    super::json(records::fresh("course", course.id).await?)
}

/// `name` required|string|max:255, `lecturer_id` required|exists:lecturers,id and `description`
/// nullable|string, each behind `sometimes` on an update. Without an `integer` rule a key Postgres
/// can't read makes the `exists` query fail.
async fn validate(args: &Args, partial: bool) -> Result<CourseFields, ToolError> {
    use Rule::*;

    let mut validator = Validator::new(args);
    let sometimes: &[Rule] = if partial { &[Sometimes] } else { &[] };
    let with = |list: &[Rule<'static>]| [sometimes, list].concat();

    validator.check("name", &with(&[Required, String, Max(255)])).await?;
    let mut lecturer_id = None;
    if validator.check("lecturer_id", &with(&[Required])).await? && args.contains_key("lecturer_id") {
        lecturer_id = super::key(args.get("lecturer_id"))?;
        let exists = match lecturer_id {
            Some(id) => Lecturer::find(id).await?.is_some(),
            None => false,
        };
        if !exists {
            let attribute = crate::php::validate::attribute_name("lecturer_id").await?;
            validator.add(
                "lecturer_id",
                crate::localization::trans_with("validation.exists", &[("attribute", &attribute)]).await?,
            );
        }
    }
    validator.check("description", &with(&[Nullable, String])).await?;
    validator.finish()?;

    Ok(CourseFields {
        name: args.get("name").and_then(Value::as_str).map(str::to_owned),
        lecturer_id,
        description: args.get("description").map(|value| value.as_str().map(str::to_owned)),
    })
}
