//! The sidebar's country chooser and language selector (`livewire:country.chooser`,
//! `livewire:language.selector` in the old `layouts/app/sidebar.blade.php`), fed by the shared
//! `countryOptions`, `languageOptions` and `countrySwitchUrl`.

use app::models::{City, Country, Meetup, Region};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

mod page_shape;

async fn countries() -> laravel::Result<Country> {
    create!(Country::factory() { code: "at" }).await?;
    create!(Country::factory() { code: "de" }).await
}

#[laravel::test(app = page_shape::app)]
async fn every_page_of_the_frame_shares_both_choosers(app: Application) -> laravel::Result<()> {
    countries().await?;

    app.get("/de/meetups")
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("languageOptions", 17)
        .contains(
            "languageOptions",
            json!({ "value": "de-AT", "label": "Deutsch (AT)", "url": "http://portal.test/change_lang_country/de-AT" }),
        )
        .has_count("countryOptions", 249)
        // The names follow the viewer's language.
        .contains(
            "countryOptions",
            json!({ "code": "at", "name": "Österreich", "flag": "http://portal.test/vendor/blade-flags/country-at.svg" }),
        )
        .equals("countrySwitchUrl", "http://portal.test/{country}/meetups")
        .equals("country", "de");

    let english = app.get("/change_lang_country/en-GB").await;
    app.get("/de/meetups")
        .with_cookies_from(&english)
        .await
        .assert_inertia()
        .contains(
            "countryOptions",
            json!({ "code": "at", "name": "Austria", "flag": "http://portal.test/vendor/blade-flags/country-at.svg" }),
        );

    Ok(())
}

#[laravel::test(app = page_shape::app)]
async fn the_country_switch_keeps_the_page_and_its_record(app: Application) -> laravel::Result<()> {
    let germany = countries().await?;
    let city = create!(City::factory() { country: &germany }).await?;
    create!(Meetup::factory() { city: &city, name: "Franken", slug: "franken" }).await?;

    app.get("/de/meetup/franken")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("countrySwitchUrl", "http://portal.test/{country}/meetup/franken");
    // `redirectRoute` rebuilt the URL from the route parameters, so a search does not travel along.
    app.get("/de/courses?search=bitcoin")
        .await
        .assert_inertia()
        .equals("countrySwitchUrl", "http://portal.test/{country}/courses");

    Ok(())
}

/// The old chooser dropped `region` when it left the country (`RegionRoutes::plain`): Bayern is no Austrian region,
/// and an unknown region code answers 404.
#[laravel::test(app = page_shape::app)]
async fn the_country_switch_leaves_the_region_behind(app: Application) -> laravel::Result<()> {
    let germany = countries().await?;
    create!(Region::factory() { country: &germany, code: "by", name: "Bayern" }).await?;

    app.get("/de/by/meetups")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("countrySwitchUrl", "http://portal.test/{country}/meetups");

    Ok(())
}

/// A route without a `{country}` segment got the code as a query parameter from `redirectRoute`.
#[laravel::test(app = page_shape::app)]
async fn a_page_without_a_country_segment_takes_the_code_as_a_query(app: Application) -> laravel::Result<()> {
    app.get("/ki-assistent")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("countrySwitchUrl", "http://portal.test/ki-assistent?country={country}");

    Ok(())
}

#[laravel::test(app = page_shape::app)]
async fn choosing_a_country_lands_on_the_same_page_in_that_country(app: Application) -> laravel::Result<()> {
    countries().await?;
    let page = app.get("/de/meetups").await.assert_inertia();
    let template = page.page().props["countrySwitchUrl"].as_str().unwrap().to_owned();
    let chosen = template.replace("{country}", "at");
    assert_eq!(chosen, "http://portal.test/at/meetups");

    app.get(chosen.trim_start_matches("http://portal.test"))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Meetups/Index")
        .equals("country", "at");

    Ok(())
}

#[laravel::test(app = page_shape::app)]
async fn choosing_a_language_switches_the_session_and_returns_to_the_page(app: Application) -> laravel::Result<()> {
    countries().await?;
    let page = app.get("/at/meetups").await.assert_inertia();
    let options = page.page().props["languageOptions"].as_array().unwrap().clone();
    let url = options
        .iter()
        .find(|option| option["value"] == "de-AT")
        .and_then(|option| option["url"].as_str())
        .unwrap()
        .to_owned();
    let back = "http://portal.test/at/meetups";

    app.get(url.trim_start_matches("http://portal.test"))
        .from(back)
        .await
        .assert_redirect_to(back)
        .assert_session_has("lang_country", "de-AT")
        .assert_session_has("locale", "de")
        .assert_session_has("lang_country_chosen", "de-AT");

    Ok(())
}
