use laravel::Application;
use laravel::testing::prelude::*;

mod page_shape;

/// No Reverb settings at all, whatever a local `.env` holds.
fn unconfigured() -> Application {
    app::testing::configure()
        .with_envs([
            ("APP_URL", "http://portal.test"),
            ("REVERB_PUBLIC_HOST", ""),
            ("REVERB_SERVER_PATH", ""),
            ("REVERB_APP_KEY", ""),
        ])
        .create()
}

/// A public socket host behind a path prefix, as production runs it.
fn behind_a_proxy() -> Application {
    app::testing::configure()
        .with_envs([
            ("APP_URL", "https://portal.example"),
            ("REVERB_PUBLIC_HOST", " ws.portal.example:6001/"),
            ("REVERB_SERVER_PATH", "/reverb/"),
            ("REVERB_APP_KEY", " app-key "),
            ("CHANGE_LOG_PRUNE_DAYS", "90"),
            ("WEBHOOKS_REQUIRE_APPROVAL", "false"),
        ])
        .create()
}

#[laravel::test(app = unconfigured)]
async fn the_websocket_docs_show_a_placeholder_until_reverb_is_configured(app: Application) -> laravel::Result<()> {
    let page = app.get("/docs/websockets").await.assert_ok().assert_inertia();

    page.component("Docs/Websockets")
        .equals("connection.scheme", "ws")
        .equals("connection.host", "portal.test")
        .equals("connection.port", 80)
        .equals("connection.has_path", false)
        .equals("connection.ws_path", "")
        .equals("connection.key", "{REVERB_APP_KEY}")
        .equals("connection.url", "ws://portal.test/app/{REVERB_APP_KEY}")
        .equals("connection.published", false)
        .equals("changesUrl", "http://portal.test/api/changes")
        .equals("maxBroadcastBytes", 10_000)
        .equals("pruneDays", 30)
        .has_count("resourceNames", 6)
        .equals("resourceNames.5", "lecturer")
        .equals("apiReferenceUrl", "http://portal.test/docs/api")
        .equals("webhooksUrl", "http://portal.test/docs/webhooks")
        .equals("seo.title", "Realtime change feed - EINUNDZWANZIG API");
    page_shape::assert_matches_fixture(&page, "Docs.Websockets");

    Ok(())
}

#[laravel::test(app = behind_a_proxy)]
async fn the_websocket_docs_follow_the_public_host_and_path(app: Application) -> laravel::Result<()> {
    let page = app.get("/docs/websockets").await.assert_ok().assert_inertia();

    page.component("Docs/Websockets")
        .equals("connection.scheme", "wss")
        .equals("connection.host", "ws.portal.example")
        .equals("connection.port", 6001)
        .equals("connection.has_path", true)
        .equals("connection.ws_path", "/reverb")
        .equals("connection.key", "app-key")
        .equals("connection.url", "wss://ws.portal.example:6001/reverb/app/app-key")
        .equals("connection.published", true)
        .equals("pruneDays", 90);
    page_shape::assert_matches_fixture(&page, "Docs.Websockets");

    Ok(())
}

#[laravel::test(app = behind_a_proxy)]
async fn the_webhook_docs_read_the_delivery_settings(app: Application) -> laravel::Result<()> {
    let page = app.get("/docs/webhooks").await.assert_ok().assert_inertia();

    page.component("Docs/Webhooks")
        .equals("subscriptionsUrl", "https://portal.example/api/webhook-subscriptions")
        .equals("changesUrl", "https://portal.example/api/changes")
        .has_count("resources", 2)
        .equals("resources.1", "meetup-event")
        .equals("timeoutSeconds", 10)
        .equals("autoDisableAfter", 10)
        .equals("requiresApproval", false)
        .equals("pruneDays", 90)
        .equals("backoffSeconds", serde_json::json!([60, 300, 1800, 7200, 21600]))
        .equals(
            "contactNpub",
            "npub1pt0kw36ue3w2g4haxq3wgm6a2fhtptmzsjlc2j2vphtcgle72qesgpjyc6",
        )
        .equals("websocketsUrl", "https://portal.example/docs/websockets")
        .equals("seo.title", "Outbound webhooks - EINUNDZWANZIG API");
    page_shape::assert_matches_fixture(&page, "Docs.Webhooks");

    Ok(())
}

#[laravel::test(app = page_shape::app)]
async fn the_assistant_page_names_the_connector_address(app: Application) -> laravel::Result<()> {
    let page = app.get("/ki-assistent").await.assert_ok().assert_inertia();

    page.component("KiAssistent")
        .equals("mcpUrl", "http://portal.test/mcp")
        .equals("apiReferenceUrl", "http://portal.test/docs/api")
        .equals("portalUrl", "http://portal.test/welcome")
        .satisfies("languages", |languages: Vec<serde_json::Value>| languages.len() > 1)
        .equals("seo.title", "EINUNDZWANZIG mit Claude verbinden");
    page_shape::assert_matches_fixture(&page, "KiAssistent");

    Ok(())
}

#[laravel::test(app = page_shape::app)]
async fn the_rabbit_hole_page_carries_only_its_head(app: Application) -> laravel::Result<()> {
    let page = app.get("/kaninchenbau").await.assert_ok().assert_inertia();

    page.component("Kaninchenbau")
        .equals("seo.title", "Follow the Rabbit - Bitcoin-Reise");
    page_shape::assert_matches_fixture(&page, "Kaninchenbau");

    Ok(())
}

#[laravel::test(app = behind_a_proxy)]
async fn the_api_reference_renders_scalar_with_the_document_inline(app: Application) -> laravel::Result<()> {
    let html = app
        .get("/docs/api")
        .await
        .assert_ok()
        .assert_header("content-type", "text/html; charset=utf-8")
        .assert_see_html("<title>EINUNDZWANZIG API</title>")
        .assert_see_html(r#"<script src="https://cdn.jsdelivr.net/npm/@scalar/api-reference"></script>"#)
        .assert_see_html("Scalar.createApiReference('#app', {")
        .assert_see_html(r#""theme":"laravel""#)
        .text();

    let document = html
        .split_once("content: ")
        .and_then(|(_, rest)| rest.split_once(",\n        ...{"))
        .map(|(document, _)| document)
        .expect("the viewer carries the document inline");
    let document: serde_json::Value = serde_json::from_str(document)?;
    assert_eq!(document["info"]["title"], "EINUNDZWANZIG API");
    assert_eq!(document["servers"][1]["url"], "https://portal.example/api");

    // `Authorization: Bearer <your-token>` in the description, escaped as Blade's `@json` does.
    assert!(html.contains(r"Bearer \u003Cyour-token\u003E"));
    assert_eq!(html.matches("</script>").count(), 2);

    Ok(())
}

#[laravel::test(app = behind_a_proxy)]
async fn the_openapi_document_is_the_php_apps_with_this_hosts_server(app: Application) -> laravel::Result<()> {
    let document = app
        .get("/docs/api.json")
        .await
        .assert_ok()
        .assert_header("content-type", "application/json")
        .json();

    assert_eq!(document["openapi"], "3.1.2");
    assert_eq!(document["info"]["title"], "EINUNDZWANZIG API");
    assert_eq!(document["info"]["version"], "2.0.0");
    assert_eq!(
        document["servers"],
        serde_json::json!([
            { "url": "https://portal.einundzwanzig.space/api", "description": "Production" },
            { "url": "https://portal.example/api", "description": "Local" },
        ])
    );
    for path in [
        "/meetups",
        "/cities",
        "/changes",
        "/webhook-subscriptions/{webhookSubscription}",
    ] {
        assert!(document["paths"][path].is_object(), "{path} is documented");
    }
    assert!(
        document["info"]["description"]
            .as_str()
            .is_some_and(|description| description.contains("[/docs/websockets](/docs/websockets)"))
    );

    Ok(())
}
