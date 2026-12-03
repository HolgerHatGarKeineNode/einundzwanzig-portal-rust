//! The PHP app's `Api\CourseEventController`: a lecturer's own course dates.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::changes::Action;
use crate::http::requests::course_event::{self as requests, CourseEventFields, set_course_event_fields};
use crate::http::requests::input;
use crate::http::resources::CourseEventResource;
use crate::models::{CourseEvent, User};

#[laravel::query]
pub struct CourseEventFilters {
    course_id: Option<Value>,
}

/// `CourseEventController::index`: the user's own dates, the latest first.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<CourseEventFilters>,
) -> laravel::Result<Json<Value>> {
    // `$request->filled('course_id')` then `$request->integer('course_id')`: text that isn't a
    // number filters on 0.
    let course = filters
        .course_id
        .map(|value| crate::php::query_string(Some(&value)).trim().to_owned())
        .filter(|text| !text.is_empty())
        .map(|text| text.parse::<i64>().unwrap_or(0));

    let events = CourseEvent::query()
        .with((CourseEvent::course, CourseEvent::city))
        .filter(CourseEvent::created_by.eq(user.id))
        .when(course.is_some(), |query| {
            query.filter(CourseEvent::course_id.eq(course.unwrap_or_default()))
        })
        .order_by(CourseEvent::from.desc())
        .get()
        .await?;

    Ok(Json(
        json!({ "data": events.iter().map(CourseEventResource::with_neighbours).collect::<Vec<_>>() }),
    ))
}

/// `CourseEventController::store`.
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    let input = input(&request);
    requests::authorize_store(&user, &input).await?;
    let fields = requests::validate(&input, false).await?;
    let event = create(&fields, &user).await?;

    Ok(Json(json!({ "data": fresh_resource(event.id).await? }))
        .into_response()
        .with_status(201))
}

/// `CourseEventController::update`.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let mut event = find(&id).await?;
    let input = input(&request);
    requests::authorize_update(&user, &event, &input).await?;
    let fields = requests::validate(&input, true).await?;
    save(&mut event, &fields, &user).await?;

    Ok(Json(json!({ "data": fresh_resource(event.id).await? })))
}

/// `CourseEvent::create($validated)` as the user, recorded.
pub(crate) async fn create(fields: &CourseEventFields, user: &User) -> laravel::Result<CourseEvent> {
    let event = set_course_event_fields!(CourseEvent::create().created_by(Some(user.id)), fields).await?;
    crate::changes::course_event(&event, Action::Created, Some(user.id)).await?;

    Ok(event)
}

/// `$courseEvent->update($validated)`, recorded when anything changed.
pub(crate) async fn save(event: &mut CourseEvent, fields: &CourseEventFields, user: &User) -> laravel::Result<()> {
    let before = event.updated_at;
    set_course_event_fields!(event.update(), fields).await?;
    if event.updated_at != before {
        crate::changes::course_event(event, Action::Updated, Some(user.id)).await?;
    }

    Ok(())
}

/// Implicit binding of `{courseEvent}` as the PHP app answers it: a key that isn't a number is a
/// Postgres error (500), a missing row Laravel's `ModelNotFoundException`.
pub(crate) async fn find(id: &str) -> laravel::Result<CourseEvent> {
    let Ok(key) = id.parse::<i64>() else {
        return Err(laravel::abort(500));
    };

    CourseEvent::find(key)
        .await?
        .ok_or_else(|| crate::http::model_not_found("CourseEvent", key))
}

/// `CourseEventResource::make($courseEvent->fresh())`.
async fn fresh_resource(id: i64) -> laravel::Result<CourseEventResource> {
    let event = CourseEvent::find(id)
        .await?
        .ok_or_else(|| crate::http::model_not_found("CourseEvent", id))?;

    Ok(CourseEventResource::new(&event))
}
