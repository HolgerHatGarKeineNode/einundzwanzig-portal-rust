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
