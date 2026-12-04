//! The PHP app's `CourseIso8601TimestampsApiTest` (issue #145): `GET /api/courses/{course}` builds
//! its event list by hand, so it gains the `from_iso` / `to_iso` twins of `CourseEventResource`
//! next to the deprecated strings, which stay byte for byte.

use app::http::resources::CourseEventResource;
use app::models::{Course, CourseEvent};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

async fn course_with_event(app: &Application) -> laravel::Result<(Course, CourseEvent)> {
    // `show()` filters against now, and the expected strings are literals.
    app.travel_to("2026-09-01T12:00:00Z".parse::<Timestamp>()?);
    let course = Course::factory().create().await?;
    let event = create!(CourseEvent::factory() {
        course: &course,
        from: "2026-09-16T17:00:00Z".parse::<Timestamp>()?,
        to: "2026-09-16T20:30:00Z".parse::<Timestamp>()?,
    })
    .await?;

    Ok((course, event))
}

#[laravel::test]
async fn the_course_lists_its_events_with_iso_twins_beside_the_old_strings(app: Application) -> laravel::Result<()> {
    let (course, _) = course_with_event(&app).await?;

    app.get(format!("/api/courses/{}", course.id))
        .await
        .assert_ok()
        .assert_json_path("events.0.from", "2026-09-16T17:00:00.000000Z")
        .assert_json_path("events.0.to", "2026-09-16T20:30:00.000000Z")
        .assert_json_path("events.0.from_iso", "2026-09-16T17:00:00+00:00")
        .assert_json_path("events.0.to_iso", "2026-09-16T20:30:00+00:00");

    Ok(())
}

/// The hand-built list and the resource are two producers of one shape; this keeps them from
/// drifting apart again.
#[laravel::test]
async fn the_course_emits_the_timestamps_of_the_course_event_resource(app: Application) -> laravel::Result<()> {
    let (course, event) = course_with_event(&app).await?;

    let detail = app.get(format!("/api/courses/{}", course.id)).await.assert_ok().json();
    let fresh = CourseEvent::find_or_fail(event.id).await?;
    let resource = serde_json::to_value(CourseEventResource::new(&fresh))?;
    for field in ["from", "to", "from_iso", "to_iso"] {
        assert_eq!(detail["events"][0][field], resource[field], "{field}");
    }

    Ok(())
}
