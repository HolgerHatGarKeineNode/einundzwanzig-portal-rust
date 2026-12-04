//! `CreateCourseEventTool`, `ListMyCourseEventsTool` and `UpdateCourseEventTool`.

use serde::Serialize;
use serde_json::Value;

use super::resolve::{self, Scope};
use super::{Args, Outcome, ToolError, error, present};
use crate::http::handlers::course_events;
use crate::http::requests::course_event as requests;
use crate::http::resources::CourseEventResource;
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
    let course_id =
        filled(args.get("course_id")).then(|| args.get("course_id").map_or(0, super::super::protocol::php_int));
    let events = CourseEvent::query()
        .filter(CourseEvent::created_by.eq(user.id))
        .when_some(course_id, |query, course_id| {
            query.filter(CourseEvent::course_id.eq(course_id))
        })
        .with((CourseEvent::course, CourseEvent::city))
        .order_by(CourseEvent::from.desc())
        .get()
        .await?;

    super::json(events.iter().map(ListedCourseEvent::new).collect::<Vec<_>>())
}

/// A row of the list: the resource the write tools answer with, and the `nostr_status` the raw
/// model list used to carry.
#[derive(Serialize)]
struct ListedCourseEvent {
    #[serde(flatten)]
    resource: CourseEventResource,
    nostr_status: Option<String>,
}

impl ListedCourseEvent {
    fn new(event: &CourseEvent) -> Self {
        Self {
            resource: CourseEventResource::with_neighbours(event),
            nostr_status: event.nostr_status.clone(),
        }
    }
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
