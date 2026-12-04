//! `CreateCourseEventTool`, `ListMyCourseEventsTool` and `UpdateCourseEventTool`.

use serde_json::Value;

use super::resolve::{self, Scope};
use super::{Args, Outcome, ToolError, error, present};
use crate::http::handlers::course_events;
use crate::http::requests::course_event as requests;
use crate::http::resources::CourseEventResource;
use crate::mcp::records;
use crate::models::{Course, CourseEvent, CourseEventPolicy, User};

pub async fn create(mut args: Args, user: &User) -> Result<Outcome, ToolError> {
    if !CourseEventPolicy::create(user) {
        return error("Nicht berechtigt, einen Kurstermin anzulegen.");
    }
    if !present(args.get("course_id")) {
        match resolve::owned_by_name(&args, "courses", user, "Kurse", "course").await? {
            Ok(id) => {
                args.insert("course_id".to_owned(), Value::from(id));
            }
            Err(message) => return error(message),
        }
    }
    // A course event may be announced before its place is settled.
    if let Some(message) =
        resolve::merge_foreign_key(&mut args, "city", "city_id", &Scope::all("cities"), "Städte", false).await?
    {
        return error(message);
    }
    let fields = requests::validate(&args, false).await?;
    // The target course decides, as on the REST store (the PHP tool asked only `create`, so a date
    // could be added to any course by id).
    if let Some(course_id) = fields.course_id
        && !may_add_to(user, course_id).await?
    {
        return error("Nur der Ersteller des Kurses oder ein Super-Admin darf Kurs-Events für diesen Kurs anlegen.");
    }
    let event = course_events::create(&fields, user).await?;

    resource(event.id).await
}

pub async fn list_mine(args: Args, user: &User) -> Result<Outcome, ToolError> {
    if !CourseEventPolicy::view_any(user) {
        return error("Nicht authentifiziert.");
    }
    // `$request->filled('course_id')`, then `$request->integer('course_id')`.
    let mut condition = format!("created_by = {}", user.id);
    if filled(args.get("course_id")) {
        let course_id = args.get("course_id").map_or(0, super::super::protocol::php_int);
        condition.push_str(&format!(" AND course_id = {course_id}"));
    }
    let events = records::select("course-event", &condition, &[], Some("\"from\" DESC"), None).await?;
    let mut data = Vec::with_capacity(events.len());
    for mut event in events {
        let course = records::partial("courses", &["id", "name"], event.get("course_id")).await?;
        let city = records::partial("cities", &["id", "name"], event.get("city_id")).await?;
        event.insert("course".to_owned(), course);
        event.insert("city".to_owned(), city);
        data.push(Value::Object(event));
    }

    super::json(data)
}

pub async fn update(mut args: Args, user: &User) -> Result<Outcome, ToolError> {
    let event = match super::key(args.get("id"))? {
        Some(id) => CourseEvent::find(id).await?,
        None => None,
    };
    let Some(mut event) = event else {
        return error("Kurs-Event nicht gefunden.");
    };
    if !user.owns(event.created_by).await? {
        return error("Nur der Ersteller des Kurs-Events oder ein Super-Admin darf es ändern.");
    }
    if let Some(message) = resolve::merge_foreign_key(
        &mut args,
        "course",
        "course_id",
        &Scope::owned("courses", user),
        "Kurse",
        false,
    )
    .await?
    {
        return error(message);
    }
    if let Some(message) =
        resolve::merge_foreign_key(&mut args, "city", "city_id", &Scope::all("cities"), "Städte", false).await?
    {
        return error(message);
    }
    let fields = requests::validate(&args, true).await?;
    // Moving the event asks the target course (security fix F2; the PHP tool checked only the event,
    // so an event could be moved into any course by id).
    if let Some(target) = fields.course_id.filter(|id| *id != event.course_id)
        && !may_add_to(user, target).await?
    {
        return error("Nur der Ersteller des Kurses oder ein Super-Admin darf Kurs-Events in diesen Kurs verschieben.");
    }
    course_events::save(&mut event, &fields, user).await?;

    resource(event.id).await
}

/// Whether `user` may put a date into the course `course_id`; a missing course fails closed.
async fn may_add_to(user: &User, course_id: i64) -> Result<bool, ToolError> {
    Ok(match Course::find(course_id).await? {
        Some(course) => CourseEventPolicy::create_for_course(user, &course).await?,
        None => false,
    })
}

/// `InteractsWithData::filled`: a bool or an array counts, any other value once it isn't blank.
fn filled(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(_) | Value::Array(_) | Value::Object(_)) => true,
        Some(value) => super::text(value).is_ok_and(|text| !crate::php::trim(&text).is_empty()),
    }
}

/// `CourseEventResource::make($courseEvent->fresh())->resolve()`.
async fn resource(id: i64) -> Result<Outcome, ToolError> {
    let event = CourseEvent::find(id).await?.ok_or(ToolError::Internal)?;

    super::json(CourseEventResource::new(&event))
}
