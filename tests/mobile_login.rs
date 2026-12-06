use app::login::nostr_profile::FetchNostrProfile;
use app::models::{LoginKey, PersonalAccessToken, User};
use k256::schnorr::SigningKey;
use laravel::Application;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;
use sha2::{Digest, Sha256};

mod log_capture;
use log_capture::Logs;

fn app() -> Application {
    app::testing::configure()
        .with_env(
            "CIPHERSWEET_KEY",
            "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
        )
        .create()
}

/// The app sign-ins once the owner has confirmed the apps' event shape.
fn rejecting_app() -> Application {
    app::testing::configure()
        .with_env(
            "CIPHERSWEET_KEY",
            "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
        )
        .with_env("MOBILE_TOKEN_REJECT_FOREIGN_RELAY", "true")
        .create()
}

fn app_url(path: &str) -> String {
    format!("{}/{path}", laravel::config().app.url.trim_end_matches('/'))
}

const SECRET: [u8; 32] = [9; 32];

/// A kind-22242 event for `k1`, signed as Amber signs it (NIP-55).
fn signed_event(k1: &str) -> Value {
    tagged_event(json!([["challenge", k1]]))
}

/// A NIP-42 AUTH for a relay that passed on `k1` as its own challenge.
fn relay_auth(k1: &str) -> Value {
    tagged_event(json!([["relay", "wss://evil.example"], ["challenge", k1]]))
}

fn tagged_event(tags: Value) -> Value {
    let key = SigningKey::from_slice(&SECRET).unwrap();
    let pubkey = hex::encode(key.verifying_key().to_bytes());
    let created_at = laravel::now().timestamp().as_second();
    let id = Sha256::digest(serde_json::to_string(&json!([0, pubkey, created_at, 22242, tags, ""])).unwrap());
    let sig = key.sign_raw(&id, &[0; 32]).unwrap();

    json!({
        "id": hex::encode(id), "pubkey": pubkey, "created_at": created_at, "kind": 22242,
        "tags": tags, "content": "", "sig": hex::encode(sig.to_bytes()),
    })
}

fn deep_link_token(page: &TestResponse) -> String {
    let inertia = page.assert_inertia();
    inertia.component("Auth/AppHandoff");
    let link = inertia.prop("deepLink").unwrap().as_str().unwrap().to_owned();

    link.strip_prefix("einundzwanzig://auth?token=")
        .expect("the app's deep link")
        .replace("%7C", "|")
}

async fn tokens_named(name: &str) -> laravel::Result<usize> {
    Ok(PersonalAccessToken::query()
        .filter(PersonalAccessToken::name.eq(name))
        .count()
        .await? as usize)
}

#[laravel::test(app = app)]
async fn only_the_apps_redirect_uri_is_accepted(app: Application) {
    app.get("/auth/mobile?redirect_uri=https://evil.example/")
        .await
        .assert_status(403);
    let page = app.get("/auth/mobile?device_name=Pixel").await;
    page.assert_inertia()
        .component("Auth/MobileLogin")
        .equals("userName", Value::Null)
        .equals("deviceName", "Pixel")
        .equals("statusUrl", app_url("auth/mobile/status"));
    page.assert_session_has("mobile_auth.device_name", "Pixel")
        .assert_session_has("mobile_auth.redirect_uri", "einundzwanzig://auth");
}

#[laravel::test(app = app)]
async fn a_wallet_signature_hands_the_app_one_token(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let page = app.get("/auth/mobile?device_name=Pixel").await;
    let k1 = page.session("mobile_auth_k1").unwrap().as_str().unwrap().to_owned();

    app.get("/auth/mobile/status")
        .with_cookies_from(&page)
        .await
        .assert_json(json!({ "url": null }));
    app::login::record_login_key(&k1, user.id).await?;
    let complete = app_url(&format!("auth/mobile/complete/{k1}"));
    app.get("/auth/mobile/status")
        .with_cookies_from(&page)
        .await
        .assert_json(json!({ "url": complete }));

    let handoff = app.get(&complete).with_cookies_from(&page).await;
    let token = deep_link_token(&handoff);
    assert_eq!(
        PersonalAccessToken::find_by_bearer(&token)
            .await?
            .map(|token| token.tokenable_id),
        Some(user.id)
    );
    assert_eq!(tokens_named("Pixel").await?, 1);

    // The key is spent: the k1 mints no second token.
    assert_eq!(LoginKey::query().filter(LoginKey::k1.eq(&k1)).count().await?, 0);
    app.get(&complete)
        .with_cookies_from(&page)
        .await
        .assert_status(302)
        .assert_header("location", &app_url("auth/mobile"));
    app.get("/auth/mobile/complete/not-a-k1").await.assert_not_found();

    Ok(())
}

#[laravel::test(app = app)]
async fn a_signed_in_user_confirms_or_switches_account(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let page = app.get("/auth/mobile?device_name=Tablet").acting_as(&user).await;
    page.assert_inertia()
        .equals("userName", user.name.as_str())
        .equals("lnurl", Value::Null);

    let handoff = app
        .post("/auth/mobile/confirm")
        .acting_as(&user)
        .with_cookies_from(&page)
        .await;
    deep_link_token(&handoff);
    assert_eq!(tokens_named("Tablet").await?, 1);

    app.post("/auth/mobile/confirm")
        .await
        .assert_status(302)
        .assert_header("location", &app_url("login"));

    let page = app.get("/auth/mobile?device_name=Tablet").acting_as(&user).await;
    app.post("/auth/mobile/switch-account")
        .acting_as(&user)
        .with_cookies_from(&page)
        .await
        .assert_status(302)
        .assert_header(
            "location",
            &app_url("auth/mobile?redirect_uri=einundzwanzig%3A%2F%2Fauth&device_name=Tablet"),
        )
        .assert_guest();

    Ok(())
}

#[laravel::test(app = app)]
async fn switching_account_keeps_the_device_name_rfc_3986_encoded(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let page = app
        .get("/auth/mobile?device_name=Parity%20Tablet")
        .acting_as(&user)
        .await;

    // `route()` encodes the query per RFC 3986: a space is `%20`, never `+`.
    app.post("/auth/mobile/switch-account")
        .acting_as(&user)
        .with_cookies_from(&page)
        .await
        .assert_status(302)
        .assert_header(
            "location",
            &app_url("auth/mobile?redirect_uri=einundzwanzig%3A%2F%2Fauth&device_name=Parity%20Tablet"),
        );

    Ok(())
}

#[laravel::test(app = app)]
async fn amber_s_web_fallback_logs_in_the_signer(app: Application) -> laravel::Result<()> {
    let queue = queue::fake().only::<FetchNostrProfile>();
    let launcher = app.get("/auth/mobile/nostr?device_name=Phone").await;
    let k1 = launcher
        .assert_inertia()
        .component("Auth/MobileNostrLaunch")
        .prop("k1")
        .unwrap()
        .as_str()
        .unwrap()
        .to_owned();
    let payload = urlencoding(&signed_event(&k1).to_string());

    let handoff = app
        .get(format!("/auth/mobile/signed/{k1}/{payload}"))
        .with_cookies_from(&launcher)
        .await;
    deep_link_token(&handoff);
    assert_eq!(tokens_named("Phone").await?, 1);
    let signer = User::query().first().await?.unwrap();
    queue.assert_pushed_where::<FetchNostrProfile>(|job| job.user_id == Some(signer.id));

    // A wrong signature or a payload without an event goes back to the sign-in page.
    let mut forged = signed_event(&k1);
    forged["sig"] = json!("00".repeat(64));
    for path in [
        format!("/auth/mobile/signed/{k1}/{}", urlencoding(&forged.to_string())),
        format!("/auth/mobile/signed/{k1}"),
    ] {
        app.get(&path)
            .await
            .assert_status(302)
            .assert_header("location", &app_url("auth/mobile"));
    }

    Ok(())
}

fn urlencoding(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

#[laravel::test(app = app)]
async fn a_server_challenge_is_traded_for_a_token_once(app: Application) -> laravel::Result<()> {
    let queue = queue::fake().only::<FetchNostrProfile>();
    let challenge = app.get("/api/mobile/nostr/challenge").await;
    challenge.assert_ok().assert_json_path("ttl", 300);
    let k1 = challenge.json()["k1"].as_str().unwrap().to_owned();

    let exchange = app
        .post("/api/mobile/nostr/token")
        .json(json!({ "k1": k1, "event": signed_event(&k1), "device_name": "Pixel" }))
        .await;
    exchange.assert_ok();
    let token = exchange.json()["token"].as_str().unwrap().to_owned();
    let user = User::find(exchange.json()["user"]["id"].as_i64().unwrap())
        .await?
        .unwrap();
    assert!(user.nostr.is_some());
    queue.assert_pushed_where::<FetchNostrProfile>(|job| job.user_id == Some(user.id));

    // Spent: the same challenge mints nothing more, nor does one the server never issued.
    for k1 in [k1.clone(), "ab".repeat(32)] {
        app.post("/api/mobile/nostr/token")
            .json(json!({ "k1": k1, "event": signed_event(&k1) }))
            .await
            .assert_status(400)
            .assert_json(json!({ "status": "ERROR", "reason": "Unknown or expired challenge" }));
    }

    // The token logs out its own device only.
    app.delete("/api/mobile/token")
        .token(&token)
        .await
        .assert_ok()
        .assert_json(json!({ "status": "OK" }));
    assert!(PersonalAccessToken::find_by_bearer(&token).await?.is_none());
    app.delete("/api/mobile/token").token(&token).await.assert_status(401);

    Ok(())
}

#[laravel::test(app = app)]
async fn the_released_apps_exchange_checks_input_and_signature(app: Application) -> laravel::Result<()> {
    let k1 = "ef".repeat(32);
    app.post("/api/mobile/token")
        .json(json!({ "k1": "short", "event": "x", "device_name": "d".repeat(65) }))
        .await
        .assert_status(422)
        .assert_invalid(&["k1", "event", "device_name"]);
    app.post("/api/mobile/token")
        .json(json!({}))
        .await
        .assert_status(422)
        .assert_invalid(&["k1", "event"]);

    // `{}` is an empty PHP array, which `required` rejects, on both exchanges.
    for route in ["/api/mobile/token", "/api/mobile/nostr/token"] {
        app.post(route)
            .json(json!({ "k1": k1, "event": {} }))
            .await
            .assert_status(422)
            .assert_invalid(&["event"])
            .assert_valid(&["k1"]);
    }

    let mut forged = signed_event(&k1);
    forged["sig"] = json!("00".repeat(64));
    app.post("/api/mobile/token")
        .json(json!({ "k1": k1, "event": forged }))
        .await
        .assert_status(400)
        .assert_json(json!({ "status": "ERROR", "reason": "Signature was NOT VERIFIED" }));
    app.post("/api/mobile/token")
        .json(json!({ "k1": k1, "event": signed_event(&"ab".repeat(32)) }))
        .await
        .assert_status(400);
    assert_eq!(User::query().count().await?, 0);

    app.post("/api/mobile/token")
        .json(json!({ "k1": k1, "event": signed_event(&k1) }))
        .await
        .assert_ok()
        .assert_json_path("user.name", User::query().first().await?.map(|user| user.name));

    Ok(())
}

#[laravel::test(app = app)]
async fn the_signer_callback_leaves_the_key_the_mobile_page_polls_for(app: Application) -> laravel::Result<()> {
    let queue = queue::fake().only::<FetchNostrProfile>();
    let k1 = "12".repeat(32);
    let event = signed_event(&k1).to_string();

    app.get(format!(
        "/api/nostr-login-callback?k1=nope&event={}",
        urlencoding(&event)
    ))
    .await
    .assert_status(400)
    .assert_json(json!({ "status": "ERROR", "reason": "Invalid k1" }));
    app.get(format!(
        "/api/nostr-login-callback?k1={}&event={}",
        "34".repeat(32),
        urlencoding(&event)
    ))
    .await
    .assert_status(400)
    .assert_json(json!({ "status": "ERROR", "reason": "Signature was NOT VERIFIED" }));
    app.get(format!(
        "/api/nostr-login-callback?k1={k1}&event={}",
        urlencoding(&event)
    ))
    .await
    .assert_ok()
    .assert_json(json!({ "status": "OK" }));
    assert_eq!(LoginKey::query().filter(LoginKey::k1.eq(&k1)).count().await?, 1);
    let signer = User::query().first().await?.unwrap();
    queue.assert_pushed_times::<FetchNostrProfile>(1);
    queue.assert_pushed_where::<FetchNostrProfile>(|job| job.user_id == Some(signer.id));

    Ok(())
}

/// The released apps choose their own `k1`, and the PHP app traded the same event for a token as
/// often as it was posted within five minutes. A `k1` now buys one token; the second answer is
/// the one a stale event gets, so a replay can't be told from an expired event.
#[laravel::test(app = app)]
async fn a_k1_the_app_chose_buys_one_token_also_in_parallel(app: Application) -> laravel::Result<()> {
    let k1 = "a1".repeat(32);
    let event = signed_event(&k1);
    let exchange = || {
        app.post("/api/mobile/token")
            .json(json!({ "k1": k1, "event": event, "device_name": "Pixel" }))
            .into_future()
    };

    let (first, second) = tokio::join!(exchange(), exchange());
    let mut statuses = [first.status().as_u16(), second.status().as_u16()];
    statuses.sort_unstable();
    assert_eq!(statuses, [200, 400]);
    assert_eq!(tokens_named("Pixel").await?, 1);

    let refused = json!({ "status": "ERROR", "reason": "Signature was NOT VERIFIED" });
    exchange().await.assert_status(400).assert_json(refused.clone());
    let other = "b2".repeat(32);
    let stale = signed_event(&other);
    app.travel(301.seconds());
    app.post("/api/mobile/token")
        .json(json!({ "k1": other, "event": stale }))
        .await
        .assert_status(400)
        .assert_json(refused);
    assert_eq!(tokens_named("Pixel").await?, 1);

    Ok(())
}

/// A `LoginKey` a replayed signer callback left again, or a second completion in parallel, mints
/// no second token: the `k1` is spent when the first token is issued. The status poll only reads.
#[laravel::test(app = app)]
async fn a_mobile_completion_spends_its_k1(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake().only::<FetchNostrProfile>();
    let page = app.get("/auth/mobile?device_name=Pixel").await;
    let k1 = page.session("mobile_auth_k1").unwrap().as_str().unwrap().to_owned();
    let signer_callback = format!(
        "/api/nostr-login-callback?k1={k1}&event={}",
        urlencoding(&signed_event(&k1).to_string())
    );
    app.get(&signer_callback).await.assert_ok();
    let complete = app_url(&format!("auth/mobile/complete/{k1}"));
    for _ in 0..2 {
        app.get("/auth/mobile/status")
            .with_cookies_from(&page)
            .await
            .assert_json(json!({ "url": complete }));
    }

    let (first, second) = tokio::join!(
        app.get(&complete).with_cookies_from(&page).into_future(),
        app.get(&complete).with_cookies_from(&page).into_future()
    );
    let handed_off = [&first, &second]
        .iter()
        .filter(|response| response.status().as_u16() == 200)
        .count();
    assert_eq!(handed_off, 1);
    assert_eq!(tokens_named("Pixel").await?, 1);

    app.get(&signer_callback).await.assert_ok();
    app.get(&complete)
        .with_cookies_from(&page)
        .await
        .assert_status(302)
        .assert_header("location", &app_url("auth/mobile"));
    assert_eq!(tokens_named("Pixel").await?, 1);

    Ok(())
}

/// Amber's web fallback hands out one token per `k1`, and the `LoginKey` it leaves for the
/// polling page completes nothing more.
#[laravel::test(app = app)]
async fn amber_s_web_fallback_spends_its_k1(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake().only::<FetchNostrProfile>();
    let launcher = app.get("/auth/mobile/nostr?device_name=Phone").await;
    let k1 = launcher
        .assert_inertia()
        .prop("k1")
        .unwrap()
        .as_str()
        .unwrap()
        .to_owned();
    let signed = format!(
        "/auth/mobile/signed/{k1}/{}",
        urlencoding(&signed_event(&k1).to_string())
    );

    deep_link_token(&app.get(&signed).with_cookies_from(&launcher).await);
    app.get(&signed)
        .with_cookies_from(&launcher)
        .await
        .assert_status(302)
        .assert_header("location", &app_url("auth/mobile"));
    app.get(app_url(&format!("auth/mobile/complete/{k1}")))
        .await
        .assert_status(302)
        .assert_header("location", &app_url("auth/mobile"));
    assert_eq!(tokens_named("Phone").await?, 1);

    Ok(())
}

/// Until the owner confirms that no released app adds a NIP-42 `relay` tag, the app sign-ins take
/// a relay AUTH and only log its shape: the host and the tag names, nothing of the signer.
#[laravel::test(app = app)]
async fn the_app_sign_ins_log_a_foreign_relay_tag(app: Application) {
    let (logs, _capturing) = Logs::capture();
    let k1 = "c3".repeat(32);

    app.post("/api/mobile/token")
        .json(json!({ "k1": k1, "event": relay_auth(&k1) }))
        .await
        .assert_ok();

    let logged = logs.warned("mobile_token_relay_tag");
    assert_eq!(logged.len(), 1, "{:?}", logs.warnings());
    assert_eq!(logged[0].field("endpoint"), Some("api/mobile/token"));
    assert_eq!(logged[0].field("host"), Some("evil.example"));
    assert_eq!(logged[0].field("portal"), Some("false"));
    assert_eq!(logged[0].field("tags"), Some(r#"["relay", "challenge"]"#));
    assert_eq!(logged[0].fields.len(), 4, "{:?}", logged[0]);
}

/// With `MOBILE_TOKEN_REJECT_FOREIGN_RELAY` set, a relay AUTH answering an attacker's `k1` buys
/// nothing on any app sign-in, while an event naming the portal or none still does.
#[laravel::test(app = rejecting_app)]
async fn the_app_sign_ins_refuse_a_foreign_relay_once_switched_on(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake().only::<FetchNostrProfile>();
    let refused = json!({ "status": "ERROR", "reason": "Signature was NOT VERIFIED" });
    let k1 = "d4".repeat(32);

    app.post("/api/mobile/token")
        .json(json!({ "k1": k1, "event": relay_auth(&k1) }))
        .await
        .assert_status(400)
        .assert_json(refused.clone());
    app.get(format!(
        "/api/nostr-login-callback?k1={k1}&event={}",
        urlencoding(&relay_auth(&k1).to_string())
    ))
    .await
    .assert_status(400)
    .assert_json(refused.clone());
    app.get(format!(
        "/auth/mobile/signed/{k1}/{}",
        urlencoding(&relay_auth(&k1).to_string())
    ))
    .await
    .assert_status(302)
    .assert_header("location", &app_url("auth/mobile"));
    let challenge = app.get("/api/mobile/nostr/challenge").await.json()["k1"]
        .as_str()
        .unwrap()
        .to_owned();
    app.post("/api/mobile/nostr/token")
        .json(json!({ "k1": challenge, "event": relay_auth(&challenge) }))
        .await
        .assert_status(400)
        .assert_json(refused);
    assert_eq!(User::query().count().await?, 0);

    let portal = tagged_event(json!([
        ["relay", "wss://portal.einundzwanzig.space"],
        ["challenge", k1]
    ]));
    app.post("/api/mobile/token")
        .json(json!({ "k1": k1, "event": portal }))
        .await
        .assert_ok();
    let k1 = "e5".repeat(32);
    app.post("/api/mobile/token")
        .json(json!({ "k1": k1, "event": signed_event(&k1) }))
        .await
        .assert_ok();

    Ok(())
}
