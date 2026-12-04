use laravel::prelude::*;
use laravel::validation::Sometimes;
use serde::Serialize;
use serde_json::{Value, json};

use crate::changes::Action;
use crate::http::requests::course::{self as requests, CourseFields, Rules, set_course_fields};
use crate::http::requests::{input, unauthorized};
use crate::http::resources::{CourseResource, MediaResource, first_media_url};
use crate::models::{City, Course, CourseEvent, CoursePolicy, Lecturer, User};
use crate::php;

#[laravel::query]
pub struct CourseFilters {
    search: Option<String>,
    #[serde(rename = "withDetails")]
    with_details: Sometimes<Option<Value>>,
    selected: Sometimes<Option<Value>>,
    user_id: Sometimes<Option<Value>>,
}

/// The course picker's options, shaped exactly as the PHP app's `CourseController::index`.
pub async fn index(Query(filters): Query<CourseFilters>) -> laravel::Result<Json<Vec<CourseOption>>> {
    let with_details = !filters.with_details.is_missing();
    let search = php::truthy(filters.search.as_deref()).map(|search| format!("%{search}%"));
    let selected = filters
        .selected
        .present()
        .map(|selected| php::numeric_ids(selected.as_ref()));
    // `$request->integer('user_id')`: a value that isn't a number counts as 0.
    let creator = filters
        .user_id
        .present()
        .map(|user_id| user_id.as_ref().and_then(Value::as_str).and_then(php::int).unwrap_or(0));
    let limited = selected.is_none() && !with_details;

    let courses = Course::query()
        .with(Course::media)
        .order_by(Course::name)
        .when(with_details, |query| {
            query.with(Course::lecturer.with(Lecturer::media)).with_min(
                Course::course_events.query(|events| events.filter(CourseEvent::from.ge(laravel::now()))),
                CourseEvent::from,
            )
        })
        .when_some(creator, |query, creator| query.filter(Course::created_by.eq(creator)))
        .when_some(search, |query, search| query.filter(Course::name.like(search)))
        .when_some(selected, |query, ids| query.filter(Course::id.is_in(ids)))
        .when(limited, |query| query.limit(10))
        .get()
        .await?;

    let mut options = Vec::with_capacity(courses.len());
    for course in courses {
        options.push(match with_details {
            true => CourseOption::Detailed(CourseDetails::new(course).await?),
            false => CourseOption::Plain(PlainCourse::new(course).await?),
        });
    }

    Ok(Json(options))
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum CourseOption {
    Plain(PlainCourse),
    Detailed(CourseDetails),
}

/// The selected `id` and `name` columns as Eloquent serializes them, with the appended logo.
#[derive(Serialize)]
pub struct PlainCourse {
    id: i64,
    name: String,
    image: String,
    media: Vec<MediaResource>,
}

impl PlainCourse {
    async fn new(course: Course) -> laravel::Result<Self> {
        Ok(Self {
            image: first_media_url(&course.media, "logo", "thumb").await?,
            media: MediaResource::collection(&course.media).await?,
            id: course.id,
            name: course.name,
        })
    }
}

#[derive(Serialize)]
pub struct CourseDetails {
    id: i64,
    name: String,
    image: String,
    description: Option<String>,
    next_event: Option<String>,
    lecturer: LecturerSummary,
}

impl CourseDetails {
    async fn new(course: Course) -> laravel::Result<Self> {
        Ok(Self {
            image: first_media_url(&course.media, "logo", "thumb").await?,
            next_event: course.course_events.min(CourseEvent::from).as_ref().map(php::date::sql),
            lecturer: LecturerSummary::new(&course.lecturer).await?,
            id: course.id,
            name: course.name,
            description: course.description,
        })
    }
}

/// The PHP app's `CourseController::show`: the course and its upcoming dates.
pub async fn show(Params(id): Params<String>) -> laravel::Result<Json<CourseProfile>> {
    // Implicit route binding as the PHP app answers it: Postgres rejects a key that isn't a
    // number (500), and a missing row carries Laravel's `ModelNotFoundException` message.
    let Ok(key) = id.parse::<i64>() else {
        return Err(laravel::abort(500));
    };
    let course = Course::query()
        .with((Course::media, Course::lecturer.with(Lecturer::media)))
        .with(Course::course_events.query(|events| {
            events
                .filter(CourseEvent::from.ge(laravel::now()))
                .order_by(CourseEvent::from)
                .with(CourseEvent::city.with(City::country))
        }))
        .filter(Course::id.eq(key))
        .first()
        .await?
        .ok_or_else(|| crate::http::model_not_found("Course", id))?;

    Ok(Json(CourseProfile {
        image: first_media_url(&course.media, "logo", "preview").await?,
        portal_link: crate::http::url::to(&format!("de/course/{}", course.id)),
        lecturer: LecturerSummary::new(&course.lecturer).await?,
        events: course.course_events.iter().map(CourseDate::new).collect(),
        id: course.id,
        name: course.name,
        description: course.description,
    }))
}

#[derive(Serialize)]
pub struct CourseProfile {
    id: i64,
    name: String,
    description: Option<String>,
    image: String,
    #[serde(rename = "portalLink")]
    portal_link: String,
    lecturer: LecturerSummary,
    events: Vec<CourseDate>,
}

#[derive(Serialize)]
struct LecturerSummary {
    id: i64,
    name: String,
    subtitle: Option<String>,
    image: String,
}

impl LecturerSummary {
    async fn new(lecturer: &Lecturer) -> laravel::Result<Self> {
        Ok(Self {
            id: lecturer.id,
            name: lecturer.name.clone(),
            subtitle: lecturer.subtitle.clone(),
            image: first_media_url(&lecturer.media, "avatar", "thumb").await?,
        })
    }
}

#[derive(Serialize)]
struct CourseDate {
    id: i64,
    course_id: i64,
    city_id: Option<i64>,
    location: Option<String>,
    osm_type: Option<String>,
    osm_id: Option<i64>,
    osm_name: Option<String>,
    osm_address: Option<String>,
    osm_lat: Option<String>,
    osm_lon: Option<String>,
    from: String,
    to: String,
    from_iso: String,
    to_iso: String,
    link: String,
    city: Option<CitySummary>,
}

impl CourseDate {
    fn new(event: &CourseEvent) -> Self {
        Self {
            id: event.id,
            course_id: event.course_id,
            city_id: event.city_id,
            location: event.location.clone(),
            osm_type: event.osm_type.clone(),
            osm_id: event.osm_id,
            osm_name: event.osm_name.clone(),
            osm_address: event.osm_address.clone(),
            // The `decimal:7` cast serializes a string with all seven places.
            osm_lat: event.osm_lat.as_ref().map(|lat| lat.with_scale(7).to_string()),
            osm_lon: event.osm_lon.as_ref().map(|lon| lon.with_scale(7).to_string()),
            from: php::date::json(&event.from),
            to: php::date::json(&event.to),
            from_iso: php::date::iso8601(&event.from),
            to_iso: php::date::iso8601(&event.to),
            link: event.link.clone(),
            city: event.city.as_ref().map(|city| CitySummary {
                id: city.id,
                name: city.name.clone(),
                country_id: city.country_id,
                country: CountrySummary {
                    id: city.country.id,
                    name: city.country.name.clone(),
                    code: city.country.code.clone(),
                },
            }),
        }
    }
}

#[derive(Serialize)]
struct CitySummary {
    id: i64,
    name: String,
    country_id: i64,
    country: CountrySummary,
}

#[derive(Serialize)]
struct CountrySummary {
    id: i64,
    name: String,
    code: String,
}

/// `CourseController::store`.
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    let input = input(&request);
    if !CoursePolicy::create(&user) {
        return Err(unauthorized());
    }
    let fields = requests::validate(&input, Rules::ApiStore, None).await?;
    let course = create(&fields, &user).await?;

    Ok(Json(json!({ "data": fresh_resource(course.id).await? }))
        .into_response()
        .with_status(201))
}

/// `CourseController::update`.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let mut course = find(&id).await?;
    let input = input(&request);
    if !CoursePolicy::update(&user, &course).await? {
        return Err(unauthorized());
    }
    let fields = requests::validate(&input, Rules::ApiUpdate, None).await?;
    save(&mut course, &fields, &user).await?;

    Ok(Json(json!({ "data": fresh_resource(course.id).await? })))
}

/// `Course::create($validated)` as the user, recorded.
pub(crate) async fn create(fields: &CourseFields, user: &User) -> laravel::Result<Course> {
    let course = set_course_fields!(Course::create().created_by(Some(user.id)), fields).await?;
    crate::changes::course(&course, Action::Created, Some(user.id)).await?;

    Ok(course)
}

/// `$course->update($validated)`, recorded when anything changed.
pub(crate) async fn save(course: &mut Course, fields: &CourseFields, user: &User) -> laravel::Result<()> {
    let before = course.updated_at;
    set_course_fields!(course.update(), fields).await?;
    if course.updated_at != before {
        crate::changes::course(course, Action::Updated, Some(user.id)).await?;
    }

    Ok(())
}

/// Implicit route binding as the PHP app answers it: Postgres rejects a key that isn't a number
/// (500), and a missing row carries Laravel's `ModelNotFoundException` message.
pub(crate) async fn find(id: &str) -> laravel::Result<Course> {
    let Ok(key) = id.parse::<i64>() else {
        return Err(laravel::abort(500));
    };

    Course::find(key)
        .await?
        .ok_or_else(|| crate::http::model_not_found("Course", id))
}

/// `CourseResource::make($course->fresh())`.
pub(crate) async fn fresh_resource(id: i64) -> laravel::Result<CourseResource> {
    let course = Course::query()
        .with(Course::media)
        .filter(Course::id.eq(id))
        .first()
        .await?
        .ok_or_else(|| crate::http::model_not_found("Course", id))?;

    CourseResource::new(&course).await
}
