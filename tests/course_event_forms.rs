use app::models::{ApiChange, City, Country, Course, CourseEvent, User};
use laravel::model::create;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
use serde_json::Value;

fn app_url(path: &str) -> String {
    format!("{}/{path}", laravel::config().app.url.trim_end_matches('/'))
}

/// The JSON body an Inertia `useForm` submit sends.
fn inertia(request: TestRequest, body: Value) -> TestRequest {
    request
        .header("x-inertia", "true")
        .header("content-type", "application/json")
        .body(body.to_string())
}
#[laravel::test]
async fn the_course_owner_plans_moves_and_deletes_a_date(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let germany = create!(Country::factory() { code: "de" }).await?;
    let city = create!(City::factory() { country: &germany }).await?;
    let course = create!(Course::factory() { created_by: owner.id }).await?;
    let create_page = format!("/de/course/{}/events/create", course.id);
    let store = format!("/de/course/{}/events", course.id);
    let landing = app_url(&format!("de/course/{}", course.id));
    let body = |from_time: &str, to_time: &str| {
        json!({
            "fromDate": "2030-05-06", "fromTime": from_time, "toDate": "2030-05-06", "toTime": to_time,
            "city_id": city.id.to_string(), "location": null, "link": "https://example.org/kurs",
            "tagIds": [], "osmPlace": { "osm_type": "node", "osm_id": 42, "osm_name": "VHS",
            "osm_address": "Barthstraße 2", "osm_lat": "51.6739", "osm_lon": "8.3444" },
        })
    };

    app.get(&create_page).acting_as(&stranger).await.assert_forbidden();
    app.get(&create_page)
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Courses/EventForm")
        .equals("form.fromTime", "09:00");

    inertia(app.post(&store), body("18:00", "21:00"))
        .acting_as(&stranger)
        .await
        .assert_forbidden();
    assert_eq!(CourseEvent::query().count().await?, 0);
    inertia(app.post(&store), body("18:00", "17:00"))
        .acting_as(&owner)
        .await
        .assert_invalid(&["toTime"]);
    let mut nowhere = body("18:00", "21:00");
    nowhere["osmPlace"] = json!({});
    inertia(app.post(&store), nowhere)
        .acting_as(&owner)
        .await
        .assert_invalid(&["location"]);
    inertia(app.post(&store), body("18:00", "21:00"))
        .acting_as(&owner)
        .await
        .assert_redirect_to(landing.clone())
        .assert_session_has("status", "Event erfolgreich erstellt!");
    let event = CourseEvent::query().first().await?.unwrap();
    assert_eq!(event.created_by, Some(owner.id));
    assert_eq!(event.osm_id, Some(42));
    // Europe/Berlin in May is UTC+2.
    assert_eq!(event.from.to_string(), "2030-05-06T16:00:00Z");

    let edit = format!("/de/course/{}/events/{}", course.id, event.id);
    // The form submits its props back unchanged, so the key is the one the save validates.
    let edit_page = app.get(format!("{edit}/edit")).acting_as(&owner).await;
    edit_page.assert_inertia().equals("form.city_id", city.id.to_string());
    assert!(
        !edit_page.assert_inertia().page().props["form"]
            .as_object()
            .unwrap()
            .contains_key("cityId")
    );
    inertia(app.put(&edit), body("19:00", "21:00"))
        .acting_as(&stranger)
        .await
        .assert_forbidden();
    inertia(app.put(&edit), body("19:00", "21:00"))
        .acting_as(&owner)
        .await
        .assert_session_has("status", "Event erfolgreich aktualisiert!");
    assert_eq!(
        CourseEvent::find(event.id).await?.unwrap().from.to_string(),
        "2030-05-06T17:00:00Z"
    );

    app.delete(&edit).acting_as(&stranger).await.assert_forbidden();
    assert_eq!(CourseEvent::query().count().await?, 1);
    app.delete(&edit)
        .acting_as(&owner)
        .await
        .assert_redirect_to(landing)
        .assert_session_has("status", "Event erfolgreich gelöscht!");
    assert_eq!(CourseEvent::query().count().await?, 0);
    assert_eq!(
        ApiChange::query()
            .filter(ApiChange::action.eq("deleted"))
            .count()
            .await?,
        1
    );

    Ok(())
}

/// A URL of exactly `length` characters.
fn url_of_length(length: usize) -> String {
    let prefix = "https://example.com/";
    format!("{prefix}{}", "a".repeat(length - prefix.len()))
}

/// The PHP app's course event form (fd926e8): the link takes the 2048 of its widened column.
#[laravel::test]
async fn the_link_takes_2048_characters_when_created_or_edited(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let germany = create!(Country::factory() { code: "de" }).await?;
    let city = create!(City::factory() { country: &germany }).await?;
    let course = create!(Course::factory() { created_by: owner.id }).await?;
    let event = create!(CourseEvent::factory() { course: &course, city: &city, created_by: owner.id }).await?;
    let store = format!("/de/course/{}/events", course.id);
    let update = format!("/de/course/{}/events/{}", course.id, event.id);
    let body = |length: usize| {
        json!({
            "fromDate": "2030-05-06", "fromTime": "18:00", "toDate": "2030-05-06", "toTime": "21:00",
            "city_id": city.id.to_string(), "location": "VHS", "link": url_of_length(length),
            "tagIds": [], "osmPlace": {},
        })
    };

    for request in [app.post(&store), app.put(&update)] {
        inertia(request, body(2049))
            .acting_as(&owner)
            .await
            .assert_invalid(&["link"]);
    }
    inertia(app.post(&store), body(2048))
        .acting_as(&owner)
        .await
        .assert_session_has("status", "Event erfolgreich erstellt!");
    inertia(app.put(&update), body(2048))
        .acting_as(&owner)
        .await
        .assert_session_has("status", "Event erfolgreich aktualisiert!");
    let saved = CourseEvent::query().get().await?;
    assert_eq!(saved.len(), 2);
    assert!(saved.iter().all(|event| event.link.len() == 2048));

    Ok(())
}

/// The PHP app's 62cca2a (issue #170): in a country that requires a tag, the form reports the
/// missing one under the picker instead of seeming to reload.
#[laravel::test]
async fn a_date_in_czechia_reports_its_missing_tag(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    create!(Country::factory() { code: "de" }).await?;
    let czechia = create!(Country::factory() { code: "cz" }).await?;
    let city = create!(City::factory() { country: &czechia }).await?;
    let course = create!(Course::factory() { created_by: owner.id }).await?;

    inertia(
        app.post(format!("/de/course/{}/events", course.id)),
        json!({
            "fromDate": "2030-05-06", "fromTime": "18:00", "toDate": "2030-05-06", "toTime": "21:00",
            "city_id": city.id.to_string(), "location": "VHS", "link": "https://example.org/kurs",
            "tagIds": [], "osmPlace": {},
        }),
    )
    .acting_as(&owner)
    .await
    .assert_invalid_messages(&[("tagIds", "Bitte wähle mindestens einen Tag.")]);
    assert_eq!(CourseEvent::query().count().await?, 0);

    Ok(())
}
