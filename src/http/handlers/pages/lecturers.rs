//! `lecturers.index`: the lecturers with a date in the country.

use laravel::db;
use laravel::inertia::{self, Page};
use laravel::pagination::Paginator;
use laravel::prelude::*;
use serde::Serialize;

use crate::http::pages::{self, ListQuery, LocalMoment, Seo, Visit, country_is, seo};
use crate::models::{City, Course, CourseEvent, Lecturer, LecturerPolicy};

const PER_PAGE: u64 = 15;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LecturersIndex {
    seo: Seo,
    lecturers: Paginator<LecturerRow>,
    search: String,
    create_url: Option<String>,
}

#[derive(Serialize)]
struct LecturerRow {
    id: i64,
    name: String,
    avatar: Option<String>,
    active: bool,
    next_event: Option<NextDate>,
    more_events: u64,
    courses_count: u64,
    website: Option<String>,
    twitter_username: Option<String>,
    nostr: Option<String>,
    edit_url: Option<String>,
}

#[derive(Serialize)]
struct NextDate {
    start: LocalMoment,
    course_url: String,
    course_name: String,
}

pub async fn index(Query(query): Query<ListQuery>, request: Request) -> laravel::Result<Page> {
    let visit = Visit::of(&request).await?;
    let search = query.search();

    let mut lecturers = Lecturer::query().with(Lecturer::avatar).has_where(
        Lecturer::course_events,
        CourseEvent::city.exists_where(City::country.exists_where(country_is(&visit.country))),
    );
    // Grouped, unlike the PHP query, whose `orWhereLike`s escaped the country filter.
    if let Some(pattern) = pages::like_pattern(&search) {
        lecturers = lecturers.filter(
            Lecturer::name.like(pattern.clone())
                | Lecturer::description.like(pattern.clone())
                | Lecturer::subtitle.like(pattern),
        );
    }
    let dates_ahead = CourseEvent::query()
        .has_where(CourseEvent::course, Course::lecturer_id.expr().eq(Lecturer::id.expr()))
        .filter(CourseEvent::from.ge(laravel::now()));
    let page = lecturers
        .order_by(db::expr(db::exists(dates_ahead)).desc())
        .order_by(Lecturer::name.asc())
        .order_by(Lecturer::id.asc())
        .paginate(PER_PAGE)
        .await?
        .with_query_string();
    let mut rows = Vec::with_capacity(page.items().len());
    for lecturer in page.items() {
        rows.push(row(&visit, &request, lecturer).await?);
    }

    Ok(inertia::render(
        "Lecturers/Index",
        LecturersIndex {
            seo: Seo::new(&visit, seo::LECTURERS_INDEX).await?,
            lecturers: pages::with_rows(page, rows),
            search,
            create_url: visit.signed_in_url("lecturer-create"),
        },
    ))
}

async fn row(visit: &Visit, request: &Request, lecturer: &Lecturer) -> laravel::Result<LecturerRow> {
    let may_update = request.can(LecturerPolicy::update, lecturer).await?;
    let future = || {
        CourseEvent::query()
            .has_where(CourseEvent::course, Course::lecturer_id.eq(lecturer.id))
            .filter(CourseEvent::from.ge(laravel::now()))
    };
    let next_event = future()
        .with(CourseEvent::course)
        .order_by(CourseEvent::from.asc())
        .first()
        .await?;
    let future_count = future().count().await?;

    Ok(LecturerRow {
        id: lecturer.id,
        name: lecturer.name.clone(),
        avatar: pages::thumb(&lecturer.avatar).await?,
        active: lecturer.active,
        next_event: next_event.map(|event| NextDate {
            start: LocalMoment::of(event.from),
            course_url: visit.url(&format!("course/{}", event.course_id)),
            course_name: event.course.name.clone(),
        }),
        more_events: future_count.saturating_sub(1),
        courses_count: Course::query()
            .filter(Course::lecturer_id.eq(lecturer.id))
            .count()
            .await?,
        website: lecturer.website.clone(),
        twitter_username: lecturer.twitter_username.clone(),
        nostr: lecturer.nostr.clone(),
        edit_url: may_update.then(|| visit.url(&format!("lecturer-edit/{}", lecturer.id))),
    })
}
