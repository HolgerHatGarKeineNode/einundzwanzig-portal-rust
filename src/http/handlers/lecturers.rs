use laravel::prelude::*;
use laravel::validation::Sometimes;
use serde::Serialize;
use serde_json::{Value, json};

use crate::changes::Action;
use crate::http::requests::lecturer::{self as requests, LecturerFields, Rules, set_lecturer_fields};
use crate::http::requests::{input, unauthorized};
use crate::http::resources::{LecturerResource, MediaResource, first_media_url};
use crate::models::{Course, CourseEvent, Lecturer, LecturerPolicy, User};
use crate::php;

#[laravel::query]
pub struct LecturerFilters {
    search: Option<String>,
    #[serde(rename = "withDetails")]
    with_details: Sometimes<Option<Value>>,
    selected: Sometimes<Option<Value>>,
}

/// The lecturer picker's options, shaped exactly as the PHP app's `LecturerController::index`.
pub async fn index(Query(filters): Query<LecturerFilters>) -> laravel::Result<Json<Vec<LecturerOption>>> {
    let with_details = !filters.with_details.is_missing();
    let search = php::truthy(filters.search.as_deref()).map(|search| format!("%{search}%"));
    let selected = filters
        .selected
        .present()
        .map(|selected| php::numeric_ids(selected.as_ref()));
    let limited = selected.is_none() && !with_details;
    let upcoming = || Lecturer::course_events.query(|events| events.filter(CourseEvent::from.ge(laravel::now())));

    let lecturers = Lecturer::query()
        .with(Lecturer::media)
        .order_by(Lecturer::name)
        .when(with_details, |query| {
            query.with_count(upcoming()).with_min(upcoming(), CourseEvent::from)
        })
        .when_some(search, |query, search| query.filter(Lecturer::name.like(search)))
        .when_some(selected, |query, ids| query.filter(Lecturer::id.is_in(ids)))
        .when(limited, |query| query.limit(10))
        .get()
        .await?;

    let mut options = Vec::with_capacity(lecturers.len());
    for lecturer in lecturers {
        options.push(LecturerOption::new(lecturer, with_details).await?);
    }

    Ok(Json(options))
}

/// A lecturer with its avatar and all of its media, as Eloquent serializes the selected columns.
#[derive(Serialize)]
pub struct LecturerOption {
    id: i64,
    name: String,
    #[serde(flatten)]
    details: Option<LecturerDetails>,
    image: String,
    media: Vec<MediaResource>,
}

#[derive(Serialize)]
struct LecturerDetails {
    subtitle: Option<String>,
    future_events_count: u64,
    next_event: Option<String>,
}

impl LecturerOption {
    async fn new(lecturer: Lecturer, with_details: bool) -> laravel::Result<Self> {
        let details = with_details.then(|| LecturerDetails {
            subtitle: lecturer.subtitle.clone(),
            future_events_count: lecturer.course_events.count(),
            next_event: lecturer
                .course_events
                .min(CourseEvent::from)
                .as_ref()
                .map(php::date::sql),
        });

        Ok(Self {
            image: first_media_url(&lecturer.media, "avatar", "thumb").await?,
            media: MediaResource::collection(&lecturer.media).await?,
            id: lecturer.id,
            name: lecturer.name,
            details,
        })
    }
}

/// The PHP app's `LecturerController::show`: the profile and its courses with their next date.
pub async fn show(Params(id): Params<String>) -> laravel::Result<Json<LecturerProfile>> {
    let lecturer = find(&id).await?;
    let courses = lecturer
        .courses()
        .with(Course::media)
        .with_min(
            Course::course_events.query(|events| events.filter(CourseEvent::from.ge(laravel::now()))),
            CourseEvent::from,
        )
        .order_by(Course::name)
        .get()
        .await?;

    let mut summaries = Vec::with_capacity(courses.len());
    for course in &courses {
        summaries.push(CourseSummary {
            id: course.id,
            name: course.name.clone(),
            image: first_media_url(&course.media, "logo", "thumb").await?,
            next_event: course.course_events.min(CourseEvent::from).as_ref().map(php::date::sql),
        });
    }

    Ok(Json(LecturerProfile {
        image: first_media_url(&lecturer.media, "avatar", "preview").await?,
        id: lecturer.id,
        name: lecturer.name,
        subtitle: lecturer.subtitle,
        intro: lecturer.intro,
        description: lecturer.description,
        active: lecturer.active,
        nostr: lecturer.nostr,
        website: lecturer.website,
        twitter_username: lecturer.twitter_username,
        lightning_address: lecturer.lightning_address,
        courses: summaries,
    }))
}

/// Implicit route binding as the PHP app answers it: Postgres rejects a key that isn't a number
/// (500), and a missing row carries Laravel's `ModelNotFoundException` message.
pub(crate) async fn find(id: &str) -> laravel::Result<Lecturer> {
    let Ok(key) = id.parse::<i64>() else {
        return Err(laravel::abort(500));
    };

    Lecturer::query()
        .with(Lecturer::media)
        .filter(Lecturer::id.eq(key))
        .first()
        .await?
        .ok_or_else(|| crate::http::model_not_found("Lecturer", id))
}

#[derive(Serialize)]
pub struct LecturerProfile {
    id: i64,
    name: String,
    subtitle: Option<String>,
    intro: Option<String>,
    description: Option<String>,
    image: String,
    active: bool,
    nostr: Option<String>,
    website: Option<String>,
    twitter_username: Option<String>,
    lightning_address: Option<String>,
    courses: Vec<CourseSummary>,
}

#[derive(Serialize)]
struct CourseSummary {
    id: i64,
    name: String,
    image: String,
    next_event: Option<String>,
}

/// `LecturerController::store`.
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    let input = input(&request);
    if !LecturerPolicy::create(&user) {
        return Err(unauthorized());
    }
    let fields = requests::validate(&input, Rules::ApiStore, None).await?;
    let lecturer = create(&fields, &user).await?;

    Ok(Json(json!({ "data": fresh_resource(lecturer.id).await? }))
        .into_response()
        .with_status(201))
}

/// `LecturerController::update`.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let mut lecturer = find(&id).await?;
    let input = input(&request);
    if !LecturerPolicy::update(&user, &lecturer).await? {
        return Err(unauthorized());
    }
    let fields = requests::validate(&input, Rules::ApiUpdate, None).await?;
    save(&mut lecturer, &fields, &user).await?;

    Ok(Json(json!({ "data": fresh_resource(lecturer.id).await? })))
}

/// `Lecturer::create($validated)` as the user, recorded.
pub(crate) async fn create(fields: &LecturerFields, user: &User) -> laravel::Result<Lecturer> {
    // `team_id` is fillable, but the table has no such column: the insert fails.
    if fields.team_id {
        return Err(laravel::abort(500));
    }
    let lecturer = set_lecturer_fields!(Lecturer::create().created_by(Some(user.id)), fields).await?;
    crate::changes::lecturer(&lecturer, Action::Created, Some(user.id)).await?;

    Ok(lecturer)
}

/// `$lecturer->update($validated)`, recorded when anything changed.
pub(crate) async fn save(lecturer: &mut Lecturer, fields: &LecturerFields, user: &User) -> laravel::Result<()> {
    if fields.team_id {
        return Err(laravel::abort(500));
    }
    let before = lecturer.updated_at;
    set_lecturer_fields!(lecturer.update(), fields).await?;
    if lecturer.updated_at != before {
        crate::changes::lecturer(lecturer, Action::Updated, Some(user.id)).await?;
    }

    Ok(())
}

/// `LecturerResource::make($lecturer->fresh())`.
pub(crate) async fn fresh_resource(id: i64) -> laravel::Result<LecturerResource> {
    let lecturer = Lecturer::query()
        .with(Lecturer::media)
        .filter(Lecturer::id.eq(id))
        .first()
        .await?
        .ok_or_else(|| crate::http::model_not_found("Lecturer", id))?;

    LecturerResource::new(&lecturer).await
}
