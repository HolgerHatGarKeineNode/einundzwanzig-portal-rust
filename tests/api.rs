use app::models::{City, Country, Meetup, User};
use bech32::{Bech32, Hrp};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

const GATE_TOKEN: &str = "test-gate-token";
const MEMBER_HEX: &str = "3bf0c63fcb93463407af97a5e5ee64fa883d107ef9e558472c4eb9aaaefa459d";
const LEADER_HEX: &str = "82341f882b6eabcd2ba7f1ef90aad961cf074af15b9ef44a09f9d2a8fbfbe6a2";

fn app_with_gate_token() -> Application {
    app::testing::configure()
        .with_env("VEREIN_GATE_TOKEN", GATE_TOKEN)
        .create()
}

fn npub(hex_key: &str) -> String {
    bech32::encode::<Bech32>(Hrp::parse("npub").unwrap(), &hex::decode(hex_key).unwrap()).unwrap()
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

#[laravel::test]
async fn the_retired_meetup_endpoints_refuse_or_are_gone(app: Application) {
    app.get("/api/meetup")
        .header("accept", "application/json")
        .await
        .assert_status(401)
        .assert_json(json!({ "message": "" }));
    app.get("/api/meetup/ical")
        .header("accept", "application/json")
        .await
        .assert_not_found()
        .assert_json(json!({ "message": "" }));
}

/// The PHP app decides by `Accept` alone: a client that doesn't ask for JSON gets a page.
#[laravel::test]
async fn api_errors_are_pages_for_clients_that_do_not_ask_for_json(app: Application) {
    let response = app.get("/api/meetup").await;
    response
        .assert_status(401)
        .assert_header("content-type", "text/html; charset=utf-8")
        .assert_see_html("<h1>Unauthorized</h1>")
        .assert_see_html("/img/vin_diesel/vin_diesel");
}

fn app_in_german() -> Application {
    app::testing::configure().with_env("APP_LOCALE", "de").create()
}

/// A missing model fails route-model binding before the API switches its messages to English, so
/// its page speaks the app locale while a refusal inside the API speaks English.
#[laravel::test(app = app_in_german)]
async fn a_missing_model_page_speaks_the_app_locale(app: Application) {
    for path in ["/api/courses/999999", "/api/lecturers/999999"] {
        app.get(path)
            .await
            .assert_not_found()
            .assert_see_html("<title>Nicht gefunden</title>");
    }
    app.get("/api/meetup")
        .await
        .assert_see_html("<title>Unauthorized</title>");
}

#[laravel::test(app = app_with_gate_token)]
async fn the_gated_meetups_need_the_association_token(app: Application) {
    for authorization in [None, Some("Bearer wrong"), Some("Basic test-gate-token")] {
        let mut request = app
            .get("/api/verein/gated-meetups")
            .header("accept", "application/json");
        if let Some(authorization) = authorization {
            request = request.header("authorization", authorization);
        }
        request
            .await
            .assert_status(401)
            .assert_json(json!({ "message": "Ungültiges oder fehlendes Bearer-Token." }));
    }
}

#[laravel::test]
async fn without_a_configured_token_the_gated_meetups_stay_closed(app: Application) {
    app.get("/api/verein/gated-meetups")
        .header("accept", "application/json")
        .header("authorization", "Bearer ")
        .await
        .assert_status(401);
}

#[laravel::test(app = app_with_gate_token)]
async fn the_gated_meetups_list_their_association_members(app: Application) -> laravel::Result<()> {
    let year = laravel::now().format("%Y");
    let _http = client::fake().with(
        &format!("verein.einundzwanzig.space/api/members/{year}"),
        json!([{ "npub": npub(MEMBER_HEX) }, { "pubkey": LEADER_HEX }]),
    );
    let country = create!(Country::factory() { code: "de" }).await?;
    let city = create!(City::factory() { country: &country }).await?;
    let gated = create!(Meetup::factory() { city: &city, name: "Franken", slug: "franken" }).await?;
    create!(Meetup::factory() { city: &city }).await?;
    let member = create!(User::factory() { nostr: npub(MEMBER_HEX) }).await?;
    let leader = create!(User::factory() { nostr: npub(LEADER_HEX) }).await?;
    let outsider = create!(User::factory() { nostr: npub(&"ab".repeat(32)) }).await?;
    gated.users().attach(&member).await?;
    gated.users().attach(&outsider).await?;
    gated.leaders().attach(&leader).await?;

    // The token's scheme is matched without regard to case, as Laravel's `bearerToken()` does.
    let body = app
        .get("/api/verein/gated-meetups")
        .header("authorization", format!("bearer {GATE_TOKEN}"))
        .await
        .assert_ok()
        .json();
    assert_eq!(body.as_array().map(Vec::len), Some(1));
    assert_eq!(body[0]["id"], gated.id);
    assert_eq!(body[0]["slug"], "franken");
    assert_eq!(body[0]["country_code"], "DE");
    assert_eq!(body[0]["logo_url"], "");
    let mut npubs: Vec<String> = serde_json::from_value(body[0]["member_npubs"].clone())?;
    npubs.sort();
    let mut expected = vec![npub(MEMBER_HEX), npub(LEADER_HEX)];
    expected.sort();
    assert_eq!(npubs, expected);

    app.get("/api/verein/gated-meetups?leaders_only=yes")
        .header("authorization", format!("Bearer {GATE_TOKEN}"))
        .await
        .assert_ok()
        .assert_json(json!([{ "id": gated.id, "member_npubs": [npub(LEADER_HEX)] }]));

    Ok(())
}
