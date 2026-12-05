use laravel::testing::prelude::*;

mod page_shape;

#[laravel::test(app = page_shape::app)]
async fn the_welcome_page_renders_the_landing_props(app: Application) {
    let page = app.get("/welcome").await.assert_ok().assert_inertia();

    page.component("Welcome")
        .equals("meetupsUrl", "http://portal.test/de/meetups")
        .equals("mapUrl", "http://portal.test/de/map")
        .equals("dashboardUrl", "http://portal.test/de/dashboard")
        .equals("regionChooser", serde_json::Value::Null)
        .equals("countryUrls.at", "http://portal.test/welcome?country=at")
        .contains(
            "countries",
            serde_json::json!({
                "code": "de",
                "name": "Deutschland",
                "flag": "http://portal.test/vendor/blade-flags/country-de.svg",
            }),
        )
        .contains(
            "languages",
            serde_json::json!({ "value": "de-AT", "label": "Deutsch (AT)", "url": "http://portal.test/change_lang_country/de-AT" }),
        )
        .has_count("languages", 17)
        .has_count("countries", 249)
        .equals("seo.title", "Willkommen bei Bitcoin Meetups")
        .equals("seo.canonical", "http://portal.test/welcome")
        .equals("seo.locale", "de_DE")
        .equals("auth.user", serde_json::Value::Null)
        .equals("country", "de")
        .equals("langCountry", "de-DE");
    page_shape::assert_matches_fixture(&page, "Welcome");
}

#[laravel::test(app = page_shape::app)]
async fn the_links_follow_the_language_the_visitor_chose(app: Application) {
    let chosen = app.get("/change_lang_country/en-GB").await;
    app.get("/welcome")
        .with_cookies_from(&chosen)
        .await
        .assert_inertia()
        .equals("meetupsUrl", "http://portal.test/gb/meetups")
        .equals("dashboardUrl", "http://portal.test/gb/dashboard")
        .equals("seo.title", "Welcome to Bitcoin Meetups")
        .equals("seo.author", "twenty-one")
        .equals("countries.0.name", "Afghanistan");
}

// Owner decision 2026-12-05: an English browser on the Hungarian portal sees Hungarian.
#[laravel::test(app = page_shape::app)]
async fn a_first_visit_shows_the_portal_language_whatever_the_browser_asks_for(app: Application) {
    app.get("http://portal.huszonegy.world/welcome")
        .header("accept-language", "en-US,en;q=0.9")
        .await
        .assert_inertia()
        .equals("locale", "hu")
        .equals("langCountry", "hu-HU")
        .equals("seo.title", "Üdvözlünk a Bitcoin Meetupoknál");
}
