use app::models::{ApiChange, City, Country, Course, CourseEvent, User};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::testing::{TestRequest, TestResponse};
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

/// A Nominatim row of `AddCityFromFormTest`'s `cityResponse()`.
fn nominatim_hit(name: &str, category: &str) -> Value {
    json!({
        "osm_type": "relation",
        "osm_id": 123_456,
        "name": name,
        "display_name": format!("{name}, Kreis Soest, Nordrhein-Westfalen, Deutschland"),
        "lat": "51.6739",
        "lon": "8.3444",
        "category": category,
    })
}

async fn search_city(app: &Application, user: &User, country: &Country, query: &str) -> TestResponse {
    app.get(format!(
        "/de/course-cities?newCityCountryId={}&newCityQuery={query}",
        country.id
    ))
    .header("accept", "application/json")
    .acting_as(user)
    .await
}

/// `useCity($index)`, as the flyout posts it.
async fn use_city(app: &Application, user: &User, country: &Country, query: &str, index: i64) -> TestResponse {
    let body = json!({ "newCityCountryId": country.id.to_string(), "newCityQuery": query, "index": index });
    inertia(app.post("/de/course-cities"), body).acting_as(user).await
}

/// `AddCityFromFormTest` (053bd0c): a boundary town is kept and created with its OSM reference.
#[laravel::test]
async fn the_course_flyout_creates_a_boundary_town_with_its_osm_reference(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        "nominatim.openstreetmap.org/search*",
        json!([{
            "osm_type": "relation",
            "osm_id": 1_792_254,
            "name": "Sigulda",
            "display_name": "Sigulda, Siguldas novads, Vidzeme, Lettland",
            "lat": "57.1539",
            "lon": "24.8544",
            "category": "boundary",
            "type": "administrative",
        }, nominatim_hit("Siguldas iela", "highway")]),
    );
    let user = User::factory().create().await?;
    let country = create!(Country::factory() { code: "de" }).await?;
    let course = create!(Course::factory() { created_by: user.id }).await?;

    let found = search_city(&app, &user, &country, "Sigulda").await;
    found.assert_ok().assert_json_count_at("results", 1);
    assert_eq!(found.json()["results"][0]["osm_name"], "Sigulda");
    http.assert_sent(|request| {
        request.url().contains("countrycodes=de") && request.url().contains("featureType=settlement")
    });

    let response = use_city(&app, &user, &country, "Sigulda", 0).await;
    let city = City::query()
        .filter(City::name.eq("Sigulda"))
        .first()
        .await?
        .expect("created");
    response
        .assert_redirect()
        .assert_session_has("created_city_id", city.id);
    assert_eq!(city.country_id, country.id);
    assert_eq!((city.latitude, city.longitude), (57.1539, 24.8544));
    assert_eq!(
        (city.osm_type.as_deref(), city.osm_id),
        (Some("relation"), Some(1_792_254))
    );
    assert_eq!(
        ApiChange::query()
            .filter(ApiChange::resource.eq("city"))
            .count()
            .await?,
        1
    );

    // The flyout searches at the course-cities address.
    app.get(format!("/de/course/{}/events/create", course.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("urls.cities", app_url("de/course-cities"));

    Ok(())
}

/// Two rows for one town would split its dates across both, whatever the case of the name.
#[laravel::test]
async fn the_course_flyout_picks_a_same_named_city_in_any_case(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "nominatim.openstreetmap.org/search*",
        json!([nominatim_hit("Lippstadt", "place")]),
    );
    let user = User::factory().create().await?;
    let country = create!(Country::factory() { code: "de" }).await?;
    let existing = create!(City::factory() { country: &country, name: "LIPPSTADT" }).await?;

    use_city(&app, &user, &country, "Lippstadt", 0)
        .await
        .assert_redirect()
        .assert_session_has("created_city_id", existing.id);
    use_city(&app, &user, &country, "Lippstadt", 99)
        .await
        .assert_redirect()
        .assert_session_missing("created_city_id");
    assert_eq!(City::query().count().await?, 1);

    Ok(())
}

/// `useCity` looks the name up in the dialog's country only: a namesake abroad, older and with the
/// lower id, is neither picked nor a reason not to create the town.
#[laravel::test]
async fn the_course_flyout_looks_for_the_name_in_its_country_only(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "nominatim.openstreetmap.org/search*",
        json!([nominatim_hit("Lippstadt", "place")]),
    );
    let user = User::factory().create().await?;
    let austria = create!(Country::factory() { code: "at" }).await?;
    let abroad = create!(City::factory() { country: &austria, name: "Lippstadt" }).await?;
    let germany = create!(Country::factory() { code: "de" }).await?;

    let created = use_city(&app, &user, &germany, "Lippstadt", 0).await;
    created.assert_redirect();
    let city = City::query()
        .filter(City::country_id.eq(germany.id))
        .first()
        .await?
        .expect("the town is created in the dialog's country");
    assert_ne!(city.id, abroad.id);
    created.assert_session_has("created_city_id", city.id);

    use_city(&app, &user, &germany, "lippstadt", 0)
        .await
        .assert_session_has("created_city_id", city.id);
    assert_eq!(City::query().count().await?, 2);

    Ok(())
}

/// `search()` is fail-soft on this form: an outage reads as no town, and the short query's error
/// comes before anybody is asked.
#[laravel::test]
async fn the_course_flyout_survives_an_outage(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("nominatim.openstreetmap.org/search*", 500);
    let user = User::factory().create().await?;
    let country = create!(Country::factory() { code: "de" }).await?;

    search_city(&app, &user, &country, "L")
        .await
        .assert_status(422)
        .assert_invalid(&["newCityQuery"]);
    app.get("/de/course-cities?newCityQuery=Lippstadt")
        .header("accept", "application/json")
        .acting_as(&user)
        .await
        .assert_status(422)
        .assert_invalid(&["newCityCountryId"]);
    http.assert_nothing_sent();

    search_city(&app, &user, &country, "Lippstadt")
        .await
        .assert_ok()
        .assert_json(json!({ "results": [], "failed": false }));
    assert_eq!(City::query().count().await?, 0);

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

#[laravel::test]
async fn an_impossible_time_is_refused_and_a_skipped_hour_moves_forward(app: Application) -> laravel::Result<()> {
    let owner = create!(User::factory() { timezone: "Europe/Berlin" }).await?;
    let germany = create!(Country::factory() { code: "de" }).await?;
    let city = create!(City::factory() { country: &germany }).await?;
    let course = create!(Course::factory() { created_by: owner.id }).await?;
    let store = format!("/de/course/{}/events", course.id);
    let body = |date: &str, from_time: &str, to_time: &str| {
        json!({
            "fromDate": date, "fromTime": from_time, "toDate": date, "toTime": to_time,
            "city_id": city.id.to_string(), "location": "VHS", "link": "https://example.org/kurs",
            "tagIds": [], "osmPlace": {},
        })
    };

    // The PHP app failed on both with a 500 (P8 repair).
    inertia(app.post(&store), body("2027-03-28", "25:00", "9:00"))
        .acting_as(&owner)
        .await
        .assert_redirect()
        .assert_invalid(&["fromTime", "toTime"])
        .assert_invalid_messages(&[("fromTime", "H:i"), ("toTime", "H:i")]);
    assert_eq!(CourseEvent::query().count().await?, 0);

    // The `date` rule takes a month and day without leading zeros. Berlin skips 02:00 to 03:00 on
    // 2027-03-28, and like Carbon the save reads 02:30 as 03:30 summer time.
    inertia(app.post(&store), body("2027-3-28", "02:30", "04:00"))
        .acting_as(&owner)
        .await
        .assert_redirect_to(app_url(&format!("de/course/{}", course.id)));
    let event = CourseEvent::query().first().await?.unwrap();
    assert_eq!(event.from.to_string(), "2027-03-28T01:30:00Z");
    assert_eq!(event.to.to_string(), "2027-03-28T02:00:00Z");

    Ok(())
}

#[laravel::test]
async fn a_date_from_2100_on_is_refused(app: Application) -> laravel::Result<()> {
    let owner = create!(User::factory() { timezone: "Europe/Berlin" }).await?;
    let germany = create!(Country::factory() { code: "de" }).await?;
    let city = create!(City::factory() { country: &germany }).await?;
    let course = create!(Course::factory() { created_by: owner.id }).await?;
    let store = format!("/de/course/{}/events", course.id);
    let body = |date: &str, from_time: &str, to_time: &str| {
        json!({
            "fromDate": date, "fromTime": from_time, "toDate": date, "toTime": to_time,
            "city_id": city.id.to_string(), "location": "VHS", "link": "https://example.org/kurs",
            "tagIds": [], "osmPlace": {},
        })
    };

    // The clock ends near 9999-12-30T22:00Z, so these dates failed with a 500 (P8 repair).
    inertia(app.post(&store), body("9999-12-31", "22:00", "23:00"))
        .acting_as(&owner)
        .await
        .assert_redirect()
        .assert_invalid(&["fromDate", "toDate"])
        .assert_invalid_messages(&[("fromDate", "2100-01-01"), ("toDate", "2100-01-01")]);
    assert_eq!(CourseEvent::query().count().await?, 0);

    inertia(app.post(&store), body("2099-12-31", "22:00", "23:00"))
        .acting_as(&owner)
        .await
        .assert_redirect_to(app_url(&format!("de/course/{}", course.id)));
    let event = CourseEvent::query().first().await?.unwrap();
    assert_eq!(event.to.to_string(), "2099-12-31T22:00:00Z");

    Ok(())
}
