use app::models::{ApiChange, City, Country, User};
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

fn fields(country: &Country, name: &str, latitude: f64, longitude: f64) -> Value {
    json!({
        "name": name,
        "country_id": country.id.to_string(),
        "region_id": null,
        "osmPlace": {},
        "latitude": latitude,
        "longitude": longitude,
        "population": null,
        "population_date": null,
        "confirmDuplicate": false,
    })
}

#[laravel::test]
async fn the_create_form_saves_a_city_with_its_osm_place(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let germany = create!(Country::factory() { code: "de", name: "Deutschland" }).await?;

    app.get("/de/city-create").await.assert_redirect();
    app.get("/de/city-create")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Cities/Form")
        .equals("form.country_id", germany.id.to_string())
        .equals("canEditIdentity", true);

    let mut body = fields(&germany, " Erlangen ", 0.0, 0.0);
    body["osmPlace"] = json!({
        "osm_type": "relation",
        "osm_id": 62_376,
        "osm_name": "Erlangen",
        "osm_lat": 49.59,
        "osm_lon": 11.0,
        "wikidata": "Q3126",
    });
    inertia(app.post("/de/cities"), body.clone())
        .acting_as(&user)
        .await
        .assert_redirect()
        .assert_invalid_messages(&[("latitude", "Breiten- und Längengrad dürfen nicht beide 0 sein.")]);
    assert_eq!(City::query().count().await?, 0);

    body["latitude"] = json!(49.59);
    body["longitude"] = json!(11.0);
    inertia(app.post("/de/cities"), body)
        .acting_as(&user)
        .await
        .assert_redirect_to(app_url("de/cities"))
        .assert_session_has("status", "Stadt erfolgreich erstellt!");
    let city = City::query().first().await?.unwrap();
    assert_eq!(city.name, "Erlangen");
    assert_eq!(city.osm_id, Some(62_376));
    assert_eq!(city.wikidata.as_deref(), Some("Q3126"));
    assert_eq!(city.created_by, Some(user.id));
    assert_eq!(
        ApiChange::query()
            .filter(ApiChange::resource.eq("city"))
            .count()
            .await?,
        1
    );

    Ok(())
}

#[laravel::test]
async fn a_same_named_place_in_the_country_needs_a_confirmation(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let germany = create!(Country::factory() { code: "de" }).await?;
    let existing =
        create!(City::factory() { country: &germany, name: "Neuenkirchen", latitude: 52.4, longitude: 7.5 }).await?;

    let refused = inertia(app.post("/de/cities"), fields(&germany, "Neuenkirchen", 53.2, 9.6))
        .acting_as(&user)
        .await;
    refused.assert_redirect().assert_invalid(&["name"]);
    assert_eq!(
        refused.session("duplicateCandidates"),
        Some(&json!([{ "id": existing.id, "region": null, "latitude": 52.4, "longitude": 7.5 }]))
    );

    let mut confirmed = fields(&germany, "Neuenkirchen", 53.2, 9.6);
    confirmed["confirmDuplicate"] = json!(true);
    inertia(app.post("/de/cities"), confirmed)
        .acting_as(&user)
        .await
        .assert_redirect_to(app_url("de/cities"));
    assert_eq!(City::query().count().await?, 2);

    Ok(())
}

#[laravel::test]
async fn the_edit_form_locks_the_identity_for_others(app: Application) -> laravel::Result<()> {
    let creator = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let germany = create!(Country::factory() { code: "de" }).await?;
    let city = create!(City::factory() { country: &germany, created_by: creator.id, name: "Schwabach" }).await?;
    let edit = format!("/de/city-edit/{}", city.id);
    let save = format!("/de/cities/{}", city.id);

    app.get(&edit)
        .acting_as(&stranger)
        .await
        .assert_inertia()
        .component("Cities/Form")
        .equals("canEditIdentity", false)
        .equals("form.name", "Schwabach");
    app.get(&edit)
        .acting_as(&creator)
        .await
        .assert_inertia()
        .equals("canEditIdentity", true);

    inertia(app.put(&save), fields(&germany, "Nürnberg", 49.33, 11.02))
        .acting_as(&stranger)
        .await
        .assert_forbidden();
    inertia(app.put(&save), fields(&germany, "Schwabach", 49.33, 11.02))
        .acting_as(&stranger)
        .await
        .assert_redirect_to(app_url("de/cities"))
        .assert_session_has("status", "Stadt erfolgreich aktualisiert!");
    assert_eq!(City::find(city.id).await?.unwrap().latitude, 49.33);

    inertia(
        app.put(&save),
        fields(&germany, "Schwabach an der Rednitz", 49.33, 11.02),
    )
    .acting_as(&creator)
    .await
    .assert_redirect_to(app_url("de/cities"));
    assert_eq!(City::find(city.id).await?.unwrap().name, "Schwabach an der Rednitz");

    Ok(())
}
