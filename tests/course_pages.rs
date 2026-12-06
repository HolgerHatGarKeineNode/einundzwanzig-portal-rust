use app::models::{City, Country, Course, CourseEvent, Lecturer, Media, Registration, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::Value;

mod page_shape;

struct Cities {
    munich: City,
    vienna: City,
}

async fn cities() -> laravel::Result<Cities> {
    let germany = create!(Country::factory() { name: "Deutschland", code: "de" }).await?;
    let austria = create!(Country::factory() { name: "Österreich", code: "at" }).await?;

    Ok(Cities {
        munich: create!(City::factory() { country: &germany, name: "München" }).await?,
        vienna: create!(City::factory() { country: &austria, name: "Wien" }).await?,
    })
}

#[laravel::test(app = page_shape::app)]
async fn the_course_list_shows_courses_with_a_date_in_the_country(app: Application) -> laravel::Result<()> {
    let cities = cities().await?;
    let owner = User::factory().create().await?;
    let lecturer = create!(Lecturer::factory() { name: "Dozentin" }).await?;
    let past = create!(Course::factory() { lecturer: &lecturer, name: "Vorbei" }).await?;
    create!(CourseEvent::factory() { course: &past, city: &cities.munich, from: laravel::now().minus(9.days()), to: laravel::now().minus(8.days()) })
        .await?;
    let upcoming = create!(Course::factory() {
        lecturer: &lecturer,
        name: "Bitcoin für Einsteiger",
        description: "Geld und Knappheit",
        created_by: owner.id,
    })
    .await?;
    let next = create!(CourseEvent::factory() { course: &upcoming, city: &cities.munich, from: laravel::now().plus(3.days()) }).await?;
    let foreign = create!(Course::factory() { lecturer: &lecturer, name: "Bitcoin in Wien" }).await?;
    create!(CourseEvent::factory() { course: &foreign, city: &cities.vienna }).await?;

    let page = app.get("/de/courses").await.assert_ok().assert_inertia();

    page.component("Courses/Index")
        .has_count("courses.data", 2)
        .equals("courses.data.0.id", upcoming.id)
        .equals("courses.data.1.id", past.id)
        .equals(
            "courses.data.0.url",
            format!("http://portal.test/de/course/{}", upcoming.id),
        )
        .equals("courses.data.0.description", "Geld und Knappheit")
        .equals("courses.data.0.lecturer.name", "Dozentin")
        .equals("courses.data.0.lecturer.avatar", Value::Null)
        .satisfies("courses.data.0.next_event.start.iso", |iso: String| {
            iso.parse::<laravel::time::Timestamp>().unwrap().as_second() == next.from.as_second()
        })
        .equals("courses.data.1.next_event", Value::Null)
        .equals("courses.data.0.edit_url", Value::Null)
        .equals("createUrl", "http://portal.test/de/course-create")
        .equals("search", "")
        .equals("seo.title", "Bitcoin Kurse - Übersicht");
    page_shape::assert_matches_fixture(&page, "Courses.Index");

    app.get("/at/courses")
        .await
        .assert_inertia()
        .has_count("courses.data", 1)
        .equals("courses.data.0.id", foreign.id);
    app.get("/de/courses?search=knappheit")
        .await
        .assert_inertia()
        .has_count("courses.data", 1);
    // The PHP query's ungrouped `orWhereLike` listed the Viennese course here too.
    app.get("/de/courses?search=wien")
        .await
        .assert_inertia()
        .has_count("courses.data", 0);

    app.get("/de/courses")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals(
            "courses.data.0.edit_url",
            format!("http://portal.test/de/course-edit/{}", upcoming.id),
        )
        .equals(
            "courses.data.0.create_event_url",
            format!("http://portal.test/de/course/{}/events/create", upcoming.id),
        )
        .equals("courses.data.1.edit_url", Value::Null)
        .equals("createUrl", "http://portal.test/de/course-create");

    Ok(())
}

#[laravel::test(app = page_shape::app)]
async fn the_course_page_lists_its_upcoming_dates(app: Application) -> laravel::Result<()> {
    let cities = cities().await?;
    let lecturer = create!(Lecturer::factory() {
        name: "Dozentin",
        subtitle: "Bildungsarbeit",
        intro: "Seit **2017**",
        website: "https://dozentin.example",
    })
    .await?;
    let course =
        create!(Course::factory() { lecturer: &lecturer, name: "Einsteiger", description: "- Geld\n- Wallet" }).await?;
    // No thumb generated yet, so the page falls back to the uploaded file.
    let logo = create!(Media::factory() { model: &course, file_name: "kurs.png" }).await?;
    let host = User::factory().create().await?;
    let later =
        create!(CourseEvent::factory() { course: &course, from: laravel::now().plus(9.days()), location: "Raum 2" })
            .await?;
    let next = create!(CourseEvent::factory() {
        course: &course,
        city: &cities.vienna,
        from: laravel::now().plus(2.days()),
        link: "https://anmeldung.example",
        created_by: host.id,
    })
    .await?;
    create!(CourseEvent::factory() { course: &course, from: laravel::now().minus(2.days()), to: laravel::now().minus(1.day()) }).await?;
    create!(Registration::factory() { course_event: &next }).await?;
    create!(Registration::factory() { course_event: &next, active: false }).await?;

    let path = format!("/de/course/{}", course.id);
    let page = app.get(&path).await.assert_ok().assert_inertia();

    page.component("Courses/Landingpage")
        .equals("course.name", "Einsteiger")
        .equals(
            "course.logo",
            format!("http://portal.test/storage/{}/kurs.png", logo.id),
        )
        .equals(
            "course.description_html",
            "<ul>\n<li>Geld</li>\n<li>Wallet</li>\n</ul>\n",
        )
        .equals("course.lecturer.subtitle", "Bildungsarbeit")
        .equals("course.lecturer.intro_html", "<p>Seit <strong>2017</strong></p>\n")
        .equals("course.lecturer.portrait", Value::Null)
        .has_count("events", 2)
        .equals("events.0.id", next.id)
        .equals("events.0.city", "Wien")
        .equals("events.0.registrations", 2)
        .equals("events.0.link", "https://anmeldung.example")
        .equals("events.0.edit_url", Value::Null)
        .equals("events.1.id", later.id)
        .equals("events.1.city", Value::Null)
        .equals("events.1.location", "Raum 2")
        .equals("seo.title", "Bitcoin Bildung & Kurse");
    page_shape::assert_matches_fixture(&page, "Courses.Landingpage");

    app.get(&path)
        .acting_as(&host)
        .await
        .assert_inertia()
        .equals(
            "events.0.edit_url",
            format!("http://portal.test/de/course/{}/events/{}/edit", course.id, next.id),
        )
        .equals("events.1.edit_url", Value::Null);
    app.get("/de/course/999999").await.assert_not_found();

    Ok(())
}

/// The PHP route pointed at a view that never existed, so every request was a 500, and it didn't
/// scope `{event}` to `{course}` (P8 repair).
#[laravel::test]
async fn a_course_date_link_leads_to_the_course_page(app: Application) -> laravel::Result<()> {
    create!(Country::factory() { code: "de" }).await?;
    let course = Course::factory().create().await?;
    let other = Course::factory().create().await?;
    let event = create!(CourseEvent::factory() { course: &course }).await?;

    app.get(format!("/de/course/{}/event/{}", course.id, event.id))
        .await
        .assert_redirect_to(format!(
            "{}/de/course/{}",
            laravel::config().app.url.trim_end_matches('/'),
            course.id
        ));
    app.get(format!("/de/course/{}/event/{}", other.id, event.id))
        .await
        .assert_not_found();
    // The framework's `ModelNotFound` (owner decision B1 WP3).
    app.get(format!("/de/course/{}/event/{}", other.id, event.id))
        .header("accept", "application/json")
        .await
        .assert_not_found()
        .assert_exact_json(json!({
            "message": format!("No query results for model `CourseEvent` with the key `{}`.", event.id)
        }));
    app.get(format!("/de/course/{}/event/999999999", course.id))
        .await
        .assert_not_found();
    app.get(format!("/de/course/{}/event/abc", course.id))
        .await
        .assert_not_found();
    app.get(format!("/de/course/999999999/event/{}", event.id))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test(app = page_shape::app)]
async fn the_lecturer_list_orders_by_upcoming_dates_and_counts_them(app: Application) -> laravel::Result<()> {
    let cities = cities().await?;
    let owner = User::factory().create().await?;
    let idle = create!(Lecturer::factory() { name: "Anton" }).await?;
    let idle_course = create!(Course::factory() { lecturer: &idle }).await?;
    create!(CourseEvent::factory() { course: &idle_course, city: &cities.munich, from: laravel::now().minus(5.days()), to: laravel::now().minus(4.days()) })
        .await?;
    let busy = create!(Lecturer::factory() { name: "Zora", active: true, website: "https://zora.example", created_by: owner.id }).await?;
    let first = create!(Course::factory() { lecturer: &busy, name: "Grundlagen" }).await?;
    let second = create!(Course::factory() { lecturer: &busy, name: "Lightning" }).await?;
    create!(CourseEvent::factory() { course: &first, city: &cities.munich, from: laravel::now().plus(4.days()) })
        .await?;
    create!(CourseEvent::factory() { course: &second, city: &cities.vienna, from: laravel::now().plus(2.days()) })
        .await?;
    create!(CourseEvent::factory() { course: &first, from: laravel::now().plus(8.days()) }).await?;
    let viennese = create!(Lecturer::factory() { name: "Wiener", subtitle: "Kurse in Wien" }).await?;
    create!(CourseEvent::factory() { course: create!(Course::factory() { lecturer: &viennese }), city: &cities.vienna }).await?;

    let page = app.get("/de/lecturers").await.assert_ok().assert_inertia();

    page.component("Lecturers/Index")
        .has_count("lecturers.data", 2)
        .equals("lecturers.data.0.id", busy.id)
        .equals("lecturers.data.1.id", idle.id)
        .equals("lecturers.data.0.next_event.course_name", "Lightning")
        .equals(
            "lecturers.data.0.next_event.course_url",
            format!("http://portal.test/de/course/{}", second.id),
        )
        .equals("lecturers.data.0.more_events", 2)
        .equals("lecturers.data.0.courses_count", 2)
        .equals("lecturers.data.0.active", true)
        .equals("lecturers.data.0.website", "https://zora.example")
        .equals("lecturers.data.1.next_event", Value::Null)
        .equals("lecturers.data.1.more_events", 0)
        .equals("lecturers.data.0.edit_url", Value::Null)
        .equals("createUrl", Value::Null);
    page_shape::assert_matches_fixture(&page, "Lecturers.Index");

    app.get("/at/lecturers")
        .await
        .assert_inertia()
        .has_count("lecturers.data", 2);
    app.get("/de/lecturers?search=wien")
        .await
        .assert_inertia()
        .has_count("lecturers.data", 0);
    app.get("/de/lecturers")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals(
            "lecturers.data.0.edit_url",
            format!("http://portal.test/de/lecturer-edit/{}", busy.id),
        )
        .equals("createUrl", "http://portal.test/de/lecturer-create");

    Ok(())
}
