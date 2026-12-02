use laravel::testing::prelude::*;

#[laravel::test]
async fn the_api_reports_laravels_version(app: Application) {
    app.get("/api/version")
        .await
        .assert_ok()
        .assert_json(json!({ "laravel": laravel::VERSION }));
}

/// Like the PHP app, an unknown API path answers with an empty JSON message, and no `Vary:
/// X-Inertia` because no page is involved. Unlike it, the API starts no session, so no session or
/// XSRF cookie comes back.
#[laravel::test]
async fn an_unknown_api_path_is_a_plain_json_404(app: Application) {
    for path in ["/api/nope", "/api/meetups/extra/segments"] {
        let response = app.get(path).header("accept", "text/html").await;
        response
            .assert_not_found()
            .assert_json(json!({ "message": "" }))
            .assert_header_missing("set-cookie");

        let vary = response.header("vary").unwrap_or_default().to_ascii_lowercase();
        assert!(!vary.contains("x-inertia"), "{path} varies by X-Inertia: {vary}");
    }
}
