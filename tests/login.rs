use app::login::lnurl::{self, Verdict};
use app::login::nostr_profile::FetchNostrProfile;
use app::models::{Country, LoginKey, User};
use k256::schnorr::SigningKey;
use laravel::Application;
use laravel::model::{create, update};
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

/// A key for the encrypted `email` and `public_key` columns a first login writes.
fn app() -> Application {
    app::testing::configure()
        .with_env(
            "CIPHERSWEET_KEY",
            "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
        )
        .create()
}

fn app_url(path: &str) -> String {
    format!("{}/{path}", laravel::config().app.url.trim_end_matches('/'))
}

const SECRET: [u8; 32] = [7; 32];

/// A kind-22242 event for `challenge`, signed as a NIP-07 extension signs it.
fn login_event(challenge: &str, created_at: i64) -> Value {
    let key = SigningKey::from_slice(&SECRET).unwrap();
    let pubkey = hex::encode(key.verifying_key().to_bytes());
    let tags = json!([["challenge", challenge]]);
    let id = Sha256::digest(serde_json::to_string(&json!([0, pubkey, created_at, 22242, tags, ""])).unwrap());
    let sig = key.sign_raw(&id, &[0; 32]).unwrap();

    json!({
        "id": hex::encode(id),
        "pubkey": pubkey,
        "created_at": created_at,
        "kind": 22242,
        "tags": tags,
        "content": "",
        "sig": hex::encode(sig.to_bytes()),
    })
}

fn npub() -> String {
    let key = SigningKey::from_slice(&SECRET).unwrap();
    app::login::nostr::npub(&hex::encode(key.verifying_key().to_bytes())).unwrap()
}

fn now() -> i64 {
    laravel::now().timestamp().as_second()
}

/// The login page, and the challenge it put in the session.
async fn login_page(app: &Application) -> (TestResponse, String) {
    let page = app.get("/login").await;
    let challenge = page
        .assert_inertia()
        .component("Auth/Login")
        .prop("nostrChallenge")
        .unwrap()
        .as_str()
        .unwrap()
        .to_owned();

    (page, challenge)
}

#[laravel::test(app = app)]
async fn the_login_page_issues_a_challenge_and_a_lightning_code(app: Application) {
    let page = app.get("/login").await;
    let inertia = page.assert_inertia();
    inertia
        .component("Auth/Login")
        .equals("lightningStatusUrl", app_url("login/lightning"))
        .equals("checkErrorUrl", app_url("api/check-auth-error"))
        .equals("nostrLoginUrl", app_url("login/nostr"));
    let challenge = inertia.prop("nostrChallenge").unwrap().as_str().unwrap();
    let k1 = inertia.prop("k1").unwrap().as_str().unwrap();
    assert!(app::login::is_k1(challenge) && app::login::is_k1(k1) && challenge != k1);
    assert!(inertia.prop("lnurl").unwrap().as_str().unwrap().starts_with("LNURL1"));
    assert!(
        inertia
            .prop("qrCode")
            .unwrap()
            .as_str()
            .unwrap()
            .starts_with("data:image/svg+xml;base64,")
    );
    page.assert_session_has("nostr_login_challenge", challenge)
        .assert_session_has("lightning_login_k1", k1);
}

#[laravel::test(app = app)]
async fn a_signed_challenge_logs_in_a_new_nostr_user_once(app: Application) -> laravel::Result<()> {
    let (page, challenge) = login_page(&app).await;

    let login = app
        .post("/login/nostr")
        .with_cookies_from(&page)
        .json(json!({ "signed_event": login_event(&challenge, now()) }))
        .await;
    login.assert_status(302).assert_header("location", "/de/dashboard");
    let user = User::query()
        .filter(User::nostr.eq(npub()))
        .first()
        .await?
        .expect("the user was created");
    login
        .assert_authenticated_as(&user)
        .assert_session_missing("nostr_login_challenge");

    // The challenge is spent: the same event logs in nobody a second time.
    let session_cookie = laravel::config().session.cookie.clone();
    assert_ne!(
        page.cookie(&session_cookie),
        login.cookie(&session_cookie),
        "the session id is regenerated"
    );
    app.post("/login/nostr")
        .with_cookies_from(&page)
        .json(json!({ "signed_event": login_event(&challenge, now()) }))
        .await
        .assert_invalid(&["email"])
        .assert_guest();
    assert_eq!(User::query().filter(User::nostr.eq(npub())).count().await?, 1);

    Ok(())
}

#[laravel::test(app = app)]
async fn a_known_nostr_user_is_logged_in_and_sent_where_they_wanted(app: Application) -> laravel::Result<()> {
    let queue = queue::fake().only::<FetchNostrProfile>();
    let user = create!(User::factory() { nostr: Some(npub()) }).await?;
    let wanted = app.get("/de/settings/profile").await;
    wanted.assert_status(302).assert_header("location", &app_url("login"));
    let page = app.get("/login").with_cookies_from(&wanted).await;
    let challenge = page
        .assert_inertia()
        .prop("nostrChallenge")
        .unwrap()
        .as_str()
        .unwrap()
        .to_owned();

    app.post("/login/nostr")
        .with_cookies_from(&page)
        .json(json!({ "signed_event": login_event(&challenge, now()) }))
        .await
        .assert_status(302)
        .assert_header("location", &app_url("de/settings/profile"))
        .assert_authenticated_as(&user);
    assert_eq!(User::query().count().await?, 1);
    queue.assert_pushed_where::<FetchNostrProfile>(|job| job.user_id == Some(user.id));

    Ok(())
}

#[laravel::test(app = app)]
async fn a_wrong_signature_challenge_kind_or_clock_is_refused(app: Application) {
    // The events are signed up front; a second passing before the last POST would move `+ 301` into the window.
    app.freeze_second();
    let (page, challenge) = login_page(&app).await;
    let mut forged = login_event(&challenge, now());
    forged["sig"] = json!("00".repeat(64));
    let mut tampered = login_event(&challenge, now());
    tampered["content"] = json!("changed");
    let mut wrong_kind = login_event(&challenge, now());
    wrong_kind["kind"] = json!(1);

    for event in [
        forged,
        tampered,
        wrong_kind,
        login_event(&"ab".repeat(32), now()),
        login_event(&challenge, now() - 301),
        login_event(&challenge, now() + 301),
        json!("not an event"),
        Value::Null,
    ] {
        app.post("/login/nostr")
            .with_cookies_from(&page)
            .json(json!({ "signed_event": event }))
            .await
            .assert_invalid(&["email"])
            .assert_guest();
    }

    // A failure keeps the challenge, as in the PHP app.
    app.post("/login/nostr")
        .with_cookies_from(&page)
        .json(json!({ "signed_event": login_event(&challenge, now()) }))
        .await
        .assert_status(302)
        .assert_authenticated();
}

#[laravel::test(app = app)]
async fn an_expired_challenge_is_spent_and_refused(app: Application) {
    let (page, challenge) = login_page(&app).await;
    app.travel(301.seconds());

    app.post("/login/nostr")
        .with_cookies_from(&page)
        .json(json!({ "signed_event": login_event(&challenge, now()) }))
        .await
        .assert_invalid(&["email"])
        .assert_session_missing("nostr_login_challenge")
        .assert_guest();
}

#[laravel::test(app = app)]
async fn a_challenge_from_another_session_is_refused(app: Application) {
    let (_, challenge) = login_page(&app).await;
    let (other, _) = login_page(&app).await;

    app.post("/login/nostr")
        .with_cookies_from(&other)
        .json(json!({ "signed_event": login_event(&challenge, now()) }))
        .await
        .assert_invalid(&["email"])
        .assert_guest();
}

#[laravel::test(app = app)]
async fn signed_in_users_skip_the_login_page_and_can_log_out(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    app.get("/login")
        .acting_as(&user)
        .await
        .assert_status(302)
        .assert_header("location", &app_url("dashboard"));

    app.post("/logout")
        .acting_as(&user)
        .await
        .assert_status(302)
        .assert_header("location", laravel::config().app.url.trim_end_matches('/'))
        .assert_guest();

    Ok(())
}

/// a973ae2: deleting the account runs the PHP app's `Logout` action, which invalidates the session.
/// The old session cookie then carries nothing of the account, not even its language.
#[laravel::test(app = app)]
async fn deleting_the_account_ends_its_session(app: Application) -> laravel::Result<()> {
    create!(Country::factory() { code: "us" }).await?;
    let user = create!(User::factory() { nostr: npub(), lang_country: "en-US" }).await?;
    let (page, challenge) = login_page(&app).await;
    let login = app
        .post("/login/nostr")
        .with_cookies_from(&page)
        .json(json!({ "signed_event": login_event(&challenge, now()) }))
        .await;
    login
        .assert_authenticated_as(&user)
        .assert_session_has("lang_country", "en-US");
    let profile = app_url("us/settings/profile");
    app.get(&profile)
        .with_cookies_from(&login)
        .await
        .assert_inertia()
        .component("Settings/Profile");

    app.delete("/us/settings/profile")
        .with_cookies_from(&login)
        .from(&profile)
        .form([("confirmation", "DELETE")])
        .await
        .assert_status(302)
        .assert_header("location", laravel::config().app.url.trim_end_matches('/'))
        .assert_guest();

    let old_session = app.get("/login").with_cookies_from(&login).await;
    old_session.assert_session_has("lang_country", "de-DE");
    old_session.assert_inertia().component("Auth/Login");
    assert!(User::find(user.id).await?.is_none());

    Ok(())
}

#[derive(Deserialize)]
struct LnurlVector {
    case: String,
    k1: String,
    sig: String,
    key: String,
    verdict: String,
}

/// What elliptic-php answered for each vector (`tests/fixtures/lnurl_vectors.json`, recorded with the PHP
/// app's `lnurl\auth`): `error_exception` is a PHP warning, `throwable` an exception of elliptic-php.
#[test]
fn lnurl_signatures_are_judged_as_elliptic_php_judges_them() {
    let vectors: Vec<LnurlVector> = serde_json::from_str(include_str!("fixtures/lnurl_vectors.json")).unwrap();
    for vector in vectors {
        let expected = match vector.verdict.as_str() {
            "verified" => Verdict::Verified,
            "not_verified" => Verdict::NotVerified,
            "error_exception" => Verdict::Incompatible,
            "throwable" => Verdict::Unreadable,
            other => panic!("unknown verdict {other}"),
        };
        assert_eq!(
            lnurl::verify(&vector.k1, &vector.sig, &vector.key),
            expected,
            "{}",
            vector.case
        );
        // elliptic-php reads the hybrid prefixes 06/07 as 04; its y-parity check is an `assert()`,
        // a no-op in production PHP, so the prefix is not matched against y here either.
        if vector.case == "uncompressed_key" {
            for prefix in ["06", "07"] {
                let hybrid = format!("{prefix}{}", &vector.key[2..]);
                assert_eq!(
                    lnurl::verify(&vector.k1, &vector.sig, &hybrid),
                    expected,
                    "hybrid {prefix}"
                );
            }
        }
    }
}

fn valid_vector() -> LnurlVector {
    let vectors: Vec<LnurlVector> = serde_json::from_str(include_str!("fixtures/lnurl_vectors.json")).unwrap();
    vectors.into_iter().find(|vector| vector.case == "valid").unwrap()
}

fn callback(vector: &LnurlVector) -> String {
    format!(
        "/api/lnurl-auth-callback?tag=login&action=login&k1={}&sig={}&key={}",
        vector.k1, vector.sig, vector.key
    )
}

#[laravel::test(app = app)]
async fn a_wallet_signature_completes_the_lightning_login_of_that_browser_only(
    app: Application,
) -> laravel::Result<()> {
    let wallet = valid_vector();
    let browser = json!({ "lightning_login_k1": wallet.k1 });

    app.get("/login/lightning")
        .with_session(browser.clone())
        .await
        .assert_json(json!({ "url": null }));
    app.get(callback(&wallet))
        .await
        .assert_ok()
        .assert_json(json!({ "status": "OK" }));
    let user = User::find_by_public_key(&wallet.key)
        .await?
        .expect("the wallet's user was created");

    let complete = app_url(&format!("auth/complete-lightning/{}", wallet.k1));
    app.get("/login/lightning")
        .with_session(browser.clone())
        .await
        .assert_json(json!({ "url": complete }));

    // Another browser that learned the k1 is not logged in (login CSRF).
    app.get(&complete)
        .with_session(json!({ "lightning_login_k1": "cd".repeat(32) }))
        .await
        .assert_status(302)
        .assert_header("location", &app_url("login"))
        .assert_guest();

    // A user without a Nostr identity is sent on to link one.
    app.get(&complete)
        .with_session(browser.clone())
        .await
        .assert_status(302)
        .assert_header("location", &app_url("de/settings/link-identity"))
        .assert_authenticated_as(&user);

    // The key is spent.
    assert_eq!(LoginKey::query().filter(LoginKey::k1.eq(&wallet.k1)).count().await?, 0);
    app.get(&complete)
        .with_session(browser)
        .await
        .assert_header("location", &app_url("login"))
        .assert_guest();

    Ok(())
}

#[laravel::test(app = app)]
async fn a_lightning_signature_expires_after_five_minutes(app: Application) {
    let wallet = valid_vector();
    let browser = json!({ "lightning_login_k1": wallet.k1 });
    app.get(callback(&wallet)).await.assert_ok();
    app.travel(301.seconds());

    app.get("/login/lightning")
        .with_session(browser.clone())
        .await
        .assert_json(json!({ "url": null }));
    app.get(format!("/auth/complete-lightning/{}", wallet.k1))
        .with_session(browser)
        .await
        .assert_header("location", &app_url("login"))
        .assert_guest();
}

#[laravel::test(app = app)]
async fn the_lnurl_callback_answers_failures_with_the_php_reasons(app: Application) -> laravel::Result<()> {
    let wallet = valid_vector();
    let reason = |text: &str| json!({ "status": "ERROR", "reason": text });

    app.get("/api/lnurl-auth-callback")
        .await
        .assert_status(400)
        .assert_json(reason("Invalid request parameters"));
    let mut short = valid_vector();
    short.k1.pop();
    app.get(callback(&short))
        .await
        .assert_status(400)
        .assert_json(reason("Invalid request parameters"));
    let mut wrong_k1 = valid_vector();
    wrong_k1.k1 = "cd".repeat(32);
    app.get(callback(&wrong_k1))
        .await
        .assert_status(400)
        .assert_json(reason("Signature was NOT VERIFIED"));
    assert_eq!(User::query().count().await?, 0);

    // A retired Lightning login is refused, and the polling page is told why, once.
    let mut user = User::create_for_login("retired@example.com", Some(&wallet.key), None).await?;
    update!(user {
        lightning_retired_at: Some(laravel::now().timestamp())
    })
    .await?;
    app.get(callback(&wallet))
        .await
        .assert_status(400)
        .assert_json(reason("Lightning login retired — please sign in with Nostr"));
    app.post("/api/check-auth-error")
        .json(json!({ "k1": wallet.k1, "elapsed_seconds": 4 }))
        .await
        .assert_json(
            json!({ "error": "Dieser Lightning-Zugang wurde zu Nostr migriert. Bitte melde dich mit Nostr an." }),
        );
    app.post("/api/check-auth-error")
        .json(json!({ "k1": wallet.k1, "elapsed_seconds": 4 }))
        .await
        .assert_json(json!({ "error": null }));

    Ok(())
}

#[laravel::test(app = app)]
async fn the_error_poll_reports_an_expired_session(app: Application) {
    for (body, error) in [
        (json!({}), Value::Null),
        (json!({ "k1": "ab".repeat(32), "elapsed_seconds": 299 }), Value::Null),
        (
            json!({ "k1": "ab".repeat(32), "elapsed_seconds": 300 }),
            json!("Session expired. Please try again."),
        ),
        (
            json!({ "k1": "ab".repeat(32), "elapsed_seconds": "301" }),
            json!("Session expired. Please try again."),
        ),
    ] {
        app.post("/api/check-auth-error")
            .json(body)
            .await
            .assert_ok()
            .assert_json(json!({ "error": error }));
    }
}

/// lang-country's `UserAuthenticated`: the language stored on the account comes back with a
/// Nostr login, and the dashboard link carries its country.
#[laravel::test(app = app)]
async fn a_nostr_login_restores_the_language_of_the_account(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { nostr: npub(), lang_country: "en-US" }).await?;
    let (page, challenge) = login_page(&app).await;
    page.assert_session_has("lang_country", "de-DE");

    app.post("/login/nostr")
        .with_cookies_from(&page)
        .json(json!({ "signed_event": login_event(&challenge, now()) }))
        .await
        .assert_header("location", "/us/dashboard")
        .assert_authenticated_as(&user)
        .assert_session_has("lang_country", "en-US")
        .assert_session_has("locale", "en");
    assert_eq!(
        User::find(user.id).await?.unwrap().lang_country.as_deref(),
        Some("en-US")
    );

    Ok(())
}

/// `ApplyChosenLanguageAfterLogin`: a language picked before the login beats the stored one and
/// is stored on the account.
#[laravel::test(app = app)]
async fn a_language_picked_before_a_nostr_login_wins_and_is_stored(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { nostr: npub(), lang_country: "en-US" }).await?;
    let page = app
        .get("/login")
        .with_session(json!({ "lang_country_chosen": "pl-PL" }))
        .await;
    let challenge = page
        .assert_inertia()
        .prop("nostrChallenge")
        .unwrap()
        .as_str()
        .unwrap()
        .to_owned();

    app.post("/login/nostr")
        .with_cookies_from(&page)
        .json(json!({ "signed_event": login_event(&challenge, now()) }))
        .await
        .assert_header("location", "/pl/dashboard")
        .assert_session_has("lang_country", "pl-PL")
        .assert_session_has("locale", "pl");
    assert_eq!(
        User::find(user.id).await?.unwrap().lang_country.as_deref(),
        Some("pl-PL")
    );

    Ok(())
}

/// A user without a stored language, nothing picked: the session keeps what the middleware chose.
#[laravel::test(app = app)]
async fn a_nostr_login_without_any_language_keeps_the_session_one(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { nostr: npub(), lang_country: None }).await?;
    let (page, challenge) = login_page(&app).await;

    app.post("/login/nostr")
        .with_cookies_from(&page)
        .json(json!({ "signed_event": login_event(&challenge, now()) }))
        .await
        .assert_header("location", "/de/dashboard")
        .assert_session_has("lang_country", "de-DE")
        .assert_session_has("locale", "de");
    assert_eq!(User::find(user.id).await?.unwrap().lang_country, None);

    Ok(())
}

/// `completeLogin` put the session's `lang_country` of before the login back after the listeners,
/// so the link carries the old country while `locale` and the account follow the listeners.
#[laravel::test(app = app)]
async fn a_lightning_login_keeps_the_country_but_takes_the_listeners_locale(app: Application) -> laravel::Result<()> {
    let k1 = "ab".repeat(32);
    let stored = create!(User::factory() { nostr: npub(), lang_country: "en-US" }).await?;
    app::login::record_login_key(&k1, stored.id).await?;
    let complete = app_url(&format!("auth/complete-lightning/{k1}"));

    app.get(&complete)
        .with_session(json!({ "lightning_login_k1": k1, "lang_country": "de-DE", "locale": "de" }))
        .await
        .assert_header("location", &app_url("de/dashboard"))
        .assert_authenticated_as(&stored)
        .assert_session_has("lang_country", "de-DE")
        .assert_session_has("locale", "en");

    let k1 = "cd".repeat(32);
    let chosen = create!(User::factory() { lang_country: "en-US" }).await?;
    app::login::record_login_key(&k1, chosen.id).await?;
    app.get(app_url(&format!("auth/complete-lightning/{k1}")))
        .with_session(json!({
            "lightning_login_k1": k1, "lang_country": "de-DE", "locale": "de", "lang_country_chosen": "pl-PL",
        }))
        .await
        .assert_header("location", &app_url("de/settings/link-identity"))
        .assert_session_has("lang_country", "de-DE")
        .assert_session_has("locale", "pl");
    assert_eq!(
        User::find(chosen.id).await?.unwrap().lang_country.as_deref(),
        Some("pl-PL")
    );

    Ok(())
}
