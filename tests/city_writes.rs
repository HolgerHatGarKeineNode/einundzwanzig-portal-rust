use app::models::{ApiChange, City, Country, PersonalAccessToken, Region, User};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn token(user: &User) -> laravel::Result<String> {
    let secret = laravel::str::uuid().to_string();
    let token = create!(PersonalAccessToken::factory() {
        tokenable: user,
        token: PersonalAccessToken::hash(&secret),
    })
    .await?;

    Ok(format!("{}|{secret}", token.id))
}

async fn recorded() -> laravel::Result<u64> {
    ApiChange::query().filter(ApiChange::resource.eq("city")).count().await
}

#[laravel::test]
async fn a_new_city_is_created_once_and_then_found_by_name(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let germany = create!(Country::factory() { code: "de" }).await?;
    let body = json!({ "name": " Ansbach ", "country_id": germany.id, "osm_lat": "49.3", "longitude": 10.57 });

    app.post("/api/cities").json(body.clone()).await.assert_unauthorized();
    let created = app.post("/api/cities").token(token(&user).await?).json(body).await;
    created.assert_created();
    assert_eq!(created.json()["data"]["name"], "Ansbach");
    assert_eq!(created.json()["data"]["slug"], "de-ansbach");
    let city = City::query().first().await?.unwrap();
    assert_eq!(city.latitude, 49.3);
    assert_eq!(city.created_by, Some(user.id));

    app.post("/api/cities")
        .token(token(&user).await?)
        .json(json!({ "name": "ANSBACH", "country_id": germany.id, "latitude": 1, "longitude": 1 }))
        .await
        .assert_ok()
        .assert_json_path("data.id", city.id);
    assert_eq!(City::query().count().await?, 1);
    assert_eq!(recorded().await?, 1);
    let change = ApiChange::query().first().await?.unwrap();
    assert_eq!(change.country_code.as_deref(), Some("de"));

    Ok(())
}

#[laravel::test]
async fn a_name_known_elsewhere_needs_a_reference_or_a_confirmation(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let austria = create!(Country::factory() { code: "at" }).await?;
    let germany = create!(Country::factory() { code: "de" }).await?;
    let elsewhere = create!(City::factory() {
        country: &austria,
        name: "Neuenkirchen",
        latitude: 47.5,
        longitude: 13.0,
    })
    .await?;
    let body = json!({ "name": "Neuenkirchen", "country_id": germany.id, "latitude": 52.4, "longitude": 7.5 });

    let refused = app
        .post("/api/cities")
        .token(token(&user).await?)
        .json(body.clone())
        .await;
    refused.assert_unprocessable().assert_invalid(&["name"]);
    let message = refused.json()["errors"]["name"][0]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(
        message.starts_with("There is already at least one place named Neuenkirchen."),
        "{message}"
    );
    assert!(
        message.ends_with(&format!("Existing: #{} 47.5000/13.0000", elsewhere.id)),
        "{message}"
    );

    let mut confirmed = body.clone();
    confirmed["confirm_duplicate"] = json!(true);
    for _ in 0..2 {
        app.post("/api/cities")
            .token(token(&user).await?)
            .json(confirmed.clone())
            .await
            .assert_created();
    }

    let ambiguous = app.post("/api/cities").token(token(&user).await?).json(body).await;
    ambiguous.assert_unprocessable();
    let message = ambiguous.json()["errors"]["name"][0]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(
        message.starts_with("Neuenkirchen is ambiguous in this country — 2 places"),
        "{message}"
    );

    Ok(())
}

#[laravel::test]
async fn an_osm_reference_finds_its_city(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let city = create!(City::factory() { name: "Erlangen", osm_type: "relation", osm_id: 62_376 }).await?;

    app.post("/api/cities")
        .token(token(&user).await?)
        .json(json!({
            "name": "Erlangen (Stadt)",
            "country_id": city.country_id,
            "osm_type": "relation",
            "osm_id": 62_376,
            "osm_lat": 49.59,
            "osm_lon": 11.0,
        }))
        .await
        .assert_ok()
        .assert_json_path("data.id", city.id);
    app.post("/api/cities")
        .token(token(&user).await?)
        .json(json!({ "name": "Erlangen", "country_id": city.country_id, "osm_type": "relation", "latitude": 1, "longitude": 1 }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["osm_id"]);
    assert_eq!(recorded().await?, 0);

    Ok(())
}

#[laravel::test]
async fn anyone_enriches_a_city_but_only_its_creator_renames_it(app: Application) -> laravel::Result<()> {
    let creator = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let city = create!(City::factory() { created_by: creator.id, name: "Fürth", population: 128_000 }).await?;
    let path = format!("/api/cities/{}", city.id);

    app.patch(&path)
        .token(token(&stranger).await?)
        .json(json!({ "wikidata": "Q14826", "name": "Fürth", "population": "128000" }))
        .await
        .assert_ok()
        .assert_json_path("data.wikidata", "Q14826");
    app.patch(&path)
        .token(token(&stranger).await?)
        .json(json!({ "name": "Nürnberg" }))
        .await
        .assert_forbidden();
    app.patch(&path)
        .token(token(&stranger).await?)
        .json(json!({ "population": ["128000"] }))
        .await
        .assert_forbidden();
    app.patch(&path)
        .token(token(&creator).await?)
        .json(json!({ "name": "Fürth (Bayern)", "population": 130_000 }))
        .await
        .assert_ok()
        .assert_json_path("data.population", 130_000);
    let saved = City::find(city.id).await?.unwrap();
    assert_eq!(saved.name, "Fürth (Bayern)");
    assert_eq!(saved.slug, city.slug);
    assert_eq!(recorded().await?, 2);

    let foreign_region = Region::factory().create().await?;
    app.patch(&path)
        .token(token(&creator).await?)
        .json(json!({ "region_id": foreign_region.id }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("region_id", "The given region does not belong to this country.")]);

    create!(City::factory() { country_id: city.country_id, name: "Zirndorf" }).await?;
    app.patch(&path)
        .token(token(&creator).await?)
        .json(json!({ "name": "Zirndorf" }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("name", "A city with this name already exists.")]);
    app.patch(&path)
        .token(token(&creator).await?)
        .json(json!({ "name": "Zirndorf", "confirm_duplicate": true }))
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn my_cities_are_the_ones_i_added(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let mine = create!(City::factory() { created_by: user.id, name: "Zirndorf" }).await?;
    let other = City::factory().create().await?;

    app.get("/api/my-cities")
        .token(token(&user).await?)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.id", mine.id);
    app.get(format!("/api/my-cities/{}", other.id))
        .token(token(&user).await?)
        .await
        .assert_forbidden();
    app.get(format!("/api/my-cities/{}", mine.id))
        .token(token(&user).await?)
        .await
        .assert_ok()
        .assert_json_path("data.name", "Zirndorf");

    Ok(())
}

#[laravel::test]
async fn a_city_key_that_is_no_number_is_not_found(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    // The PHP app let Postgres reject the key with a 500 (P8 repair).
    app.patch("/api/cities/abc")
        .token(token(&user).await?)
        .json(json!({}))
        .await
        .assert_not_found()
        .assert_exact_json(json!({ "message": "No query results for model [App\\Models\\City] abc" }));
    app.get("/api/my-cities/abc")
        .token(token(&user).await?)
        .await
        .assert_not_found();

    Ok(())
}
