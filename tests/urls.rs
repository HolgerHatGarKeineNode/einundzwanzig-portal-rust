use laravel::prelude::*;
use laravel::testing::prelude::*;

/// A link and a storage URL as the API builds them.
async fn url_probe() -> laravel::Result<Json<serde_json::Value>> {
    Ok(Json(json!({
        "link": app::http::url::to("de/meetup/franken"),
        "storage": app::http::url::public_storage("7/logo.png").await?,
    })))
}

/// The app in production, as the parity harness runs it, plus the probe.
fn production_app() -> Application {
    app::testing::environment()
        .with_envs([("APP_ENV", "production"), ("APP_URL", "http://portal.test")])
        .with_routing(|routing, _| {
            routing.api(|route| {
                route.get("/url-probe", url_probe);
            });
        })
        .create()
}

#[laravel::test(app = production_app)]
async fn production_links_are_https_whatever_the_client_claims(app: Application) {
    app.get("http://portal.test/api/url-probe")
        .header("x-forwarded-proto", "http")
        .await
        .assert_ok()
        .assert_json(json!({ "link": "https://portal.test/de/meetup/franken" }));
}

#[laravel::test(app = production_app)]
async fn storage_urls_come_from_app_url_not_from_a_forwarded_host(app: Application) {
    app.get("http://portal.test/api/url-probe")
        .header("x-forwarded-host", "evil.example")
        .header("x-forwarded-proto", "https")
        .await
        .assert_ok()
        .assert_json(json!({ "storage": "http://portal.test/storage/7/logo.png" }));
}

/// `Redirect::back` without a `Referer` or a previous page goes to the request's origin with a
/// slash, as the framework builds it (owner decision B1 WP3): behind nginx, which sets
/// `X-Forwarded-Proto`, that is the https site root.
#[laravel::test(app = production_app)]
async fn back_without_a_referer_goes_to_the_site_root_the_request_came_to(app: Application) {
    let response = app.get("http://portal.test/change_lang_country/de-DE").await;
    response.assert_redirect();
    assert_eq!(response.header("location"), Some("http://portal.test/"));

    let response = app
        .get("http://portal.test/change_lang_country/de-DE")
        .header("x-forwarded-proto", "https")
        .await;
    response.assert_redirect();
    assert_eq!(response.header("location"), Some("https://portal.test/"));
}

#[laravel::test(app = production_app)]
async fn back_still_follows_the_referer_or_the_previous_page(app: Application) {
    app.get("http://portal.test/change_lang_country/de-DE")
        .from("http://portal.test/de/meetups")
        .await
        .assert_redirect_to("http://portal.test/de/meetups");

    app.get("http://portal.test/change_lang_country/de-DE")
        .with_session(json!({ "_previous": { "url": "http://portal.test/de/dashboard" } }))
        .await
        .assert_redirect_to("http://portal.test/de/dashboard");

    // A Referer that is the site root itself stays as sent, slash included.
    let response = app
        .get("http://portal.test/change_lang_country/de-DE")
        .from("http://portal.test/")
        .await;
    assert_eq!(response.header("location"), Some("http://portal.test/"));
}

/// Validation's redirect back is built on the same `Redirect::back`.
#[laravel::test]
async fn a_failed_form_without_a_referer_falls_back_to_the_site_root(app: Application) -> laravel::Result<()> {
    app::testing::portal_country().await?;
    let user = laravel::model::create!(app::models::User::factory() {}).await?;

    let response = app
        .put("http://portal.test/de/settings/timezone")
        .acting_as(&user)
        .header("accept", "text/html")
        .await;

    response.assert_redirect();
    assert_eq!(response.header("location"), Some("http://portal.test/"));

    Ok(())
}
