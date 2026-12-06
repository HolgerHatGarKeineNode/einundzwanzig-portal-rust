use app::models::{ApiChange, City, Course, CourseEvent, PersonalAccessToken, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

async fn token(user: &User) -> laravel::Result<String> {
    let secret = laravel::str::uuid().to_string();
    let token = create!(PersonalAccessToken::factory() {
        tokenable: user,
        token: PersonalAccessToken::hash(&secret),
    })
    .await?;

    Ok(format!("{}|{secret}", token.id))
}

fn date(course: &Course, city: &City) -> Value {
    json!({
        "course_id": course.id,
        "city_id": city.id,
        "location": "Hinterzimmer",
        "from": "2030-05-06 18:00:00",
        "to": "2030-05-06 21:00:00",
        "link": "https://example.org/course",
    })
}

#[laravel::test]
async fn the_course_owner_adds_and_lists_a_date(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let course = create!(Course::factory() { created_by: owner.id }).await?;
    let city = City::factory().create().await?;

    let created = app
        .post("/api/course-events")
        .token(token(&owner).await?)
        .json(date(&course, &city))
        .await;
    created.assert_created();
    assert_eq!(created.json()["data"]["from_iso"], "2030-05-06T18:00:00+00:00");
    assert_eq!(created.json()["data"]["created_by"], owner.id);
    assert!(created.json()["data"].get("course").is_none());
    let change = ApiChange::query().first().await?.unwrap();
    assert_eq!(change.resource, "course-event");
    assert_eq!(change.city_id, Some(city.id));
    assert_eq!(change.payload["data"]["course"]["id"], course.id);

    let listed = app
        .get(format!("/api/course-events?course_id={}", course.id))
        .token(token(&owner).await?)
        .await;
    listed.assert_ok().assert_json_count_at("data", 1);
    assert_eq!(listed.json()["data"][0]["city"]["name"], city.name.as_str());
    app.get("/api/course-events?course_id=abc")
        .token(token(&owner).await?)
        .await
        .assert_ok()
        .assert_json_count_at("data", 0);

    let mut backwards = date(&course, &city);
    backwards["to"] = json!("2030-05-05 18:00:00");
    backwards["course_id"] = json!(999_999);
    let refused = app
        .post("/api/course-events")
        .token(token(&owner).await?)
        .json(backwards)
        .await;
    refused.assert_unprocessable().assert_invalid(&["course_id", "to"]);
    assert_eq!(
        refused.json()["errors"]["course_id"][0],
        "The specified course does not exist."
    );

    Ok(())
}

/// The PHP app let any token add dates to any course (`authorize()` asked only `create`); here
/// only who may `createForCourse` does.
#[laravel::test]
async fn a_stranger_cannot_add_a_date_to_a_foreign_course(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let course = create!(Course::factory() { created_by: owner.id }).await?;
    let city = City::factory().create().await?;

    app.post("/api/course-events")
        .token(token(&stranger).await?)
        .json(date(&course, &city))
        .await
        .assert_forbidden()
        .assert_json_path("message", "This action is unauthorized.");
    assert_eq!(CourseEvent::query().count().await?, 0);
    assert_eq!(ApiChange::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_date_moves_only_to_a_course_of_its_owner(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let foreign = create!(Course::factory() { created_by: owner.id }).await?;
    let own = create!(Course::factory() { created_by: stranger.id }).await?;
    let event = create!(CourseEvent::factory() { course: &own, created_by: stranger.id }).await?;
    let path = format!("/api/course-events/{}", event.id);

    app.patch(&path)
        .token(token(&stranger).await?)
        .json(json!({ "course_id": foreign.id }))
        .await
        .assert_forbidden();
    assert_eq!(CourseEvent::find(event.id).await?.unwrap().course_id, own.id);

    app.patch(&path)
        .token(token(&owner).await?)
        .json(json!({ "location": "x" }))
        .await
        .assert_forbidden();
    app.patch(&path)
        .token(token(&stranger).await?)
        .json(json!({ "course_id": own.id, "location": "Saal 2" }))
        .await
        .assert_ok()
        .assert_json_path("data.location", "Saal 2");

    Ok(())
}

#[laravel::test]
async fn a_date_key_that_is_no_number_is_not_found(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;

    // The PHP app let Postgres reject the key with a 500 (P8 repair).
    app.patch("/api/course-events/abc")
        .token(token(&owner).await?)
        .json(json!({}))
        .await
        .assert_not_found()
        .assert_exact_json(json!({ "message": "No query results for model [App\\Models\\CourseEvent] abc" }));

    Ok(())
}

#[laravel::test]
async fn a_date_from_2100_on_is_refused(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let course = create!(Course::factory() { created_by: owner.id }).await?;
    let city = City::factory().create().await?;
    let mut body = date(&course, &city);
    body["from"] = json!("9999-12-31 23:00:00");
    body["to"] = json!("9999-12-31 23:30:00");

    // The clock ends near 9999-12-30T22:00Z (P8 repair).
    app.post("/api/course-events")
        .token(token(&owner).await?)
        .json(body)
        .await
        .assert_unprocessable()
        .assert_invalid(&["from", "to"])
        .assert_invalid_messages(&[("from", "2100-01-01"), ("to", "2100-01-01")]);
    assert_eq!(CourseEvent::query().count().await?, 0);

    let mut body = date(&course, &city);
    body["from"] = json!("2099-12-31 22:00:00");
    body["to"] = json!("2099-12-31 23:59:59");
    app.post("/api/course-events")
        .token(token(&owner).await?)
        .json(body)
        .await
        .assert_created();

    Ok(())
}
