//! `courses.index`, `courses.landingpage` and `courses.landingpage-event`.

use laravel::db;
use laravel::inertia::{self, Page};
use laravel::model::ModelNotFound;
use laravel::pagination::Paginator;
use laravel::prelude::*;
use serde::Serialize;

use crate::http::pages::{self, ListQuery, LocalMoment, OsmPlace, Seo, Visit, country_is, markdown, seo};
use crate::models::{City, Course, CourseEvent, CourseEventPolicy, CoursePolicy, Lecturer, Registration};

const PER_PAGE: u64 = 15;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CoursesIndex {
    seo: Seo,
    courses: Paginator<CourseRow>,
    search: String,
    create_url: String,
}

#[derive(Serialize)]
struct CourseRow {
    id: i64,
    name: String,
    description: Option<String>,
    url: String,
    logo: Option<String>,
    lecturer: Option<LecturerSummary>,
    next_event: Option<NextDate>,
    edit_url: Option<String>,
    create_event_url: Option<String>,
}

#[derive(Serialize)]
struct LecturerSummary {
    id: i64,
    name: String,
    avatar: Option<String>,
}

#[derive(Serialize)]
struct NextDate {
    start: LocalMoment,
}

#[derive(Serialize)]
struct CoursesLandingpage {
    seo: Seo,
    course: LandingCourse,
    events: Vec<CourseEventCard>,
}

#[derive(Serialize)]
struct LandingCourse {
    id: i64,
    name: String,
    logo: Option<String>,
    description_html: Option<String>,
    lecturer: Option<LandingLecturer>,
}

#[derive(Serialize)]
struct LandingLecturer {
    id: i64,
    name: String,
    subtitle: Option<String>,
    avatar: Option<String>,
    portrait: Option<String>,
    intro_html: Option<String>,
    website: Option<String>,
    twitter_username: Option<String>,
    nostr: Option<String>,
}

#[derive(Serialize)]
struct CourseEventCard {
    #[serde(flatten)]
    place: OsmPlace,
    id: i64,
    from: LocalMoment,
    to: LocalMoment,
    city: Option<String>,
    registrations: u64,
    link: String,
    edit_url: Option<String>,
}

pub async fn index(Query(query): Query<ListQuery>, request: Request) -> laravel::Result<Page> {
    let visit = Visit::of(&request).await?;
    let search = query.search();

    let mut courses = Course::query()
        .with((Course::lecturer.with(Lecturer::avatar), Course::logo))
        .has_where(
            Course::course_events,
            CourseEvent::city.exists_where(City::country.exists_where(country_is(&visit.country))),
        );
    // Grouped, unlike the PHP query, whose `orWhereLike` escaped the country filter.
    if let Some(pattern) = pages::like_pattern(&search) {
        courses = courses.filter(Course::name.like(pattern.clone()) | Course::description.like(pattern));
    }
    let dates_ahead = CourseEvent::query()
        .filter(CourseEvent::course_id.expr().eq(Course::id.expr()))
        .filter(CourseEvent::from.ge(laravel::now()));
    let page = courses
        .order_by(db::expr(db::exists(dates_ahead)).desc())
        .order_by(Course::id.asc())
        .paginate(PER_PAGE)
        .await?
        .with_query_string();
    let mut rows = Vec::with_capacity(page.items().len());
    for course in page.items() {
        rows.push(row(&visit, &request, course).await?);
    }

    Ok(inertia::render(
        "Courses/Index",
        CoursesIndex {
            seo: Seo::new(&visit, seo::COURSES_INDEX).await?,
            courses: pages::with_rows(page, rows),
            search,
            // Guests too, as the PHP list showed it; `course-create` sends them to the login.
            create_url: visit.url("course-create"),
        },
    ))
}

async fn row(visit: &Visit, request: &Request, course: &Course) -> laravel::Result<CourseRow> {
    let may_update = request.can(CoursePolicy::update, course).await?;
    let may_add_date = request.can(CourseEventPolicy::create_for_course, course).await?;
    // Any future date, in whichever country: the PHP cell asked `courseEvents()` unscoped.
    let next_event = CourseEvent::query()
        .filter(CourseEvent::course_id.eq(course.id) & CourseEvent::from.ge(laravel::now()))
        .order_by(CourseEvent::from.asc())
        .first()
        .await?;
    let lecturer = &*course.lecturer;

    Ok(CourseRow {
        id: course.id,
        name: course.name.clone(),
        description: course.description.clone(),
        url: visit.url(&format!("course/{}", course.id)),
        logo: pages::thumb(&course.logo).await?,
        lecturer: Some(LecturerSummary {
            id: lecturer.id,
            name: lecturer.name.clone(),
            avatar: pages::thumb(&lecturer.avatar).await?,
        }),
        next_event: next_event.map(|event| NextDate {
            start: LocalMoment::of(event.from),
        }),
        edit_url: may_update.then(|| visit.url(&format!("course-edit/{}", course.id))),
        create_event_url: may_add_date.then(|| visit.url(&format!("course/{}/events/create", course.id))),
    })
}

pub async fn show(mut course: Course, request: Request) -> laravel::Result<Page> {
    let visit = Visit::of(&request).await?;
    course
        .load((Course::lecturer.with(Lecturer::avatar), Course::logo))
        .await?;

    let dates = CourseEvent::query()
        .with(CourseEvent::city)
        .filter(CourseEvent::course_id.eq(course.id) & CourseEvent::from.ge(laravel::now()))
        .order_by(CourseEvent::from.asc())
        .get()
        .await?;
    let mut events = Vec::with_capacity(dates.len());
    for event in &dates {
        let may_update = request.can(CourseEventPolicy::update, event).await?;
        events.push(CourseEventCard {
            place: OsmPlace::of_course_date(event),
            id: event.id,
            from: LocalMoment::of(event.from),
            to: LocalMoment::of(event.to),
            city: event.city.as_ref().map(|city| city.name.clone()),
            registrations: Registration::query()
                .filter(Registration::course_event_id.eq(event.id))
                .count()
                .await?,
            link: event.link.clone(),
            edit_url: may_update.then(|| visit.url(&format!("course/{}/events/{}/edit", course.id, event.id))),
        });
    }

    let lecturer = &*course.lecturer;
    let landing = LandingCourse {
        id: course.id,
        name: course.name.clone(),
        logo: pages::thumb(&course.logo).await?,
        description_html: markdown::optional(course.description.as_deref()),
        lecturer: Some(LandingLecturer {
            id: lecturer.id,
            name: lecturer.name.clone(),
            subtitle: lecturer.subtitle.clone(),
            avatar: pages::thumb(&lecturer.avatar).await?,
            portrait: match &*lecturer.avatar {
                Some(avatar) => Some(avatar.conversion_url_or_original("preview").await?),
                None => None,
            },
            intro_html: markdown::optional(lecturer.intro.as_deref()),
            website: lecturer.website.clone(),
            twitter_username: lecturer.twitter_username.clone(),
            nostr: lecturer.nostr.clone(),
        }),
    };

    Ok(inertia::render(
        "Courses/Landingpage",
        CoursesLandingpage {
            seo: Seo::new(&visit, seo::COURSES_LANDINGPAGE).await?,
            course: landing,
            events,
        },
    ))
}

/// `courses.landingpage-event` pointed at a view the PHP app never had, so every request to it
/// failed with a 500. A date of the course leads to the landing page, which lists the dates.
pub async fn show_event(course: Course, request: Request) -> laravel::Result<Redirect> {
    let event: CourseEvent = request.model("event").await?;
    if event.course_id != course.id {
        return Err(ModelNotFound {
            model: "CourseEvent",
            key: Some(event.id.to_string()),
        }
        .into());
    }

    Ok(Redirect::to(
        Visit::of(&request).await?.url(&format!("course/{}", course.id)),
    ))
}
