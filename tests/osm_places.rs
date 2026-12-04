use app::models::User;
use laravel::http::client;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

fn hit() -> Value {
    json!({
        "osm_type": "node",
        "osm_id": "123",
        "name": "",
        "display_name": "Hauptstraße 1, 10115 Berlin, Deutschland",
        "lat": "52.5301",
        "lon": "13.3849",
        "importance": 0.41,
        "category": "place",
        "extratags": { "wikidata": " Q64 ", "population": "3600000" },
    })
}

#[laravel::test]
async fn guests_cannot_search(app: Application) -> laravel::Result<()> {
    let http = client::fake();

    app.get("/osm/search?q=Berlin")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_hit_is_normalised_to_the_osm_columns(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        "nominatim.openstreetmap.org/search*",
        json!([hit(), { "display_name": "no id, dropped" }]),
    );
    let user = User::factory().create().await?;

    app.get("/osm/search?q=%20Hauptstra%C3%9Fe%201%20&country=DE")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json(json!([{
            "osm_type": "node",
            "osm_id": 123,
            "osm_name": "Hauptstraße 1",
            "osm_address": "Hauptstraße 1, 10115 Berlin, Deutschland",
            "osm_lat": 52.5301,
            "osm_lon": 13.3849,
            "importance": 0.41,
            "category": "place",
            "wikidata": "Q64",
            "wikipedia": null,
            "population": 3_600_000,
        }]));

    http.assert_sent(|request| {
        let url = request.url();
        url.contains("q=Hauptstra%C3%9Fe+1&")
            && url.contains("countrycodes=de")
            && url.contains("format=jsonv2")
            && url.contains("extratags=1")
            && url.contains("limit=5")
            && request
                .header("user-agent")
                .is_some_and(|agent| agent.starts_with("einundzwanzig-portal/1.0"))
    });

    Ok(())
}

#[laravel::test]
async fn a_short_query_asks_nobody(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    let user = User::factory().create().await?;

    app.get("/osm/search?q=%20ab%20")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json(json!([]));
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn an_answer_is_cached_and_an_outage_is_not(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        "nominatim.openstreetmap.org/search*",
        client::sequence().push(503).push(json!([hit()])),
    );
    let user = User::factory().create().await?;

    for expected in [0, 1, 1] {
        app.get("/osm/search?q=Hauptstrasse")
            .acting_as(&user)
            .await
            .assert_ok()
            .assert_json_count(expected);
    }
    // The outage, the answer, and then the cache.
    http.assert_sent_count(2);

    Ok(())
}

/// a77ffed: the city forms' picker is their only source of coordinates, so it is told about an
/// outage, which the event forms' picker still reads as nothing found. Neither asks for a feature
/// type, and an empty answer is cached.
#[laravel::test]
async fn the_city_forms_picker_is_told_about_an_outage(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        "nominatim.openstreetmap.org/search*",
        client::sequence().push(503).push(503).push(json!([])),
    );
    let user = User::factory().create().await?;

    app.get("/osm/search?q=Hauptweg")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json(json!([]));
    app.get("/osm/search?q=Hauptweg&required=1")
        .acting_as(&user)
        .await
        .assert_status(503)
        .assert_json(json!([]));
    for _ in 0..2 {
        app.get("/osm/search?q=Hauptweg&required=1")
            .acting_as(&user)
            .await
            .assert_ok()
            .assert_json(json!([]));
    }
    http.assert_sent_count(3);
    http.assert_not_sent(|request| request.url().contains("featureType"));

    Ok(())
}
