mod support;

use app::models::{City, Country};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_city_picker_searches_by_name(app: Application) -> laravel::Result<()> {
    support::create_php_tables().await?;
    let germany = create!(Country::factory() { name: "Germany", code: "de" }).await?;
    let husum = create!(City::factory() { country: &germany, name: "Husum" }).await?;
    create!(City::factory() { country: &germany, name: "Berlin" }).await?;

    app.get("/api/cities?search=hus")
        .await
        .assert_ok()
        .assert_exact_json(json!([{
            "id": husum.id,
            "name": "Husum",
            "country_id": germany.id,
            "country": { "id": germany.id, "name": "Germany" },
        }]));

    Ok(())
}

#[laravel::test]
async fn selected_cities_come_with_details_and_without_a_limit(app: Application) -> laravel::Result<()> {
    support::create_php_tables().await?;
    let germany = create!(Country::factory() { name: "Germany", code: "de" }).await?;
    let berlin = create!(City::factory() { country: &germany, name: "Berlin" }).await?;
    create!(City::factory() { country: &germany, name: "Husum" }).await?;
    let origin = &laravel::config().app.url;

    app.get(format!("/api/cities?withDetails&selected[]={}&selected[]=x", berlin.id))
        .await
        .assert_ok()
        .assert_exact_json(json!([{
            "id": berlin.id,
            "name": "Berlin",
            "country_id": germany.id,
            "flag": format!("{origin}/vendor/blade-flags/country-de.svg"),
            "country": { "id": germany.id, "name": "Germany", "code": "de" },
        }]));

    Ok(())
}

#[laravel::test]
async fn a_selection_without_numeric_ids_matches_nothing(app: Application) -> laravel::Result<()> {
    support::create_php_tables().await?;
    City::factory().create().await?;

    app.get("/api/cities?selected=abc")
        .await
        .assert_ok()
        .assert_exact_json(json!([]));

    Ok(())
}
