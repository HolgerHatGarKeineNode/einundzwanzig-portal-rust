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
