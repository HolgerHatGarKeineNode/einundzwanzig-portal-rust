use app::http::handlers::settings::link_identity::MERGE_INTENT;
use app::models::{Meetup, PersonalAccessToken, User};
use app::testing::portal_country;
use k256::schnorr::SigningKey;
use laravel::Application;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;
use sha2::{Digest, Sha256};

/// A key for the encrypted `public_key` column of the Lightning accounts.
fn app() -> Application {
    app::testing::configure()
        .with_env(
            "CIPHERSWEET_KEY",
            "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
        )
        .create()
}

fn url(path: &str) -> String {
    format!("{}/{path}", laravel::config().app.url.trim_end_matches('/'))
}

const SECRET: [u8; 32] = [9; 32];

const LINKED: &str = "Dein Nostr-Konto wurde erfolgreich verbunden. Lightning ist für dieses Konto jetzt deaktiviert — melde dich künftig mit Nostr an.";
const MERGED: &str = "Dein Nostr-Konto wurde erfolgreich verbunden. Lightning ist für dieses Konto jetzt deaktiviert — melde dich künftig mit Nostr an. Die Companion-App wurde dabei abgemeldet: melde dich dort einmalig neu mit deinem Nostr-Schlüssel an.";

/// A kind-22242 event for `challenge` with `content`, signed as a NIP-07 extension signs it.
fn signed_event(challenge: &str, content: &str) -> Value {
    let key = SigningKey::from_slice(&SECRET).unwrap();
    let pubkey = hex::encode(key.verifying_key().to_bytes());
    let created_at = laravel::now().timestamp().as_second();
    let tags = json!([["challenge", challenge]]);
    let id = Sha256::digest(serde_json::to_string(&json!([0, pubkey, created_at, 22242, tags, content])).unwrap());
    let sig = key.sign_raw(&id, &[0; 32]).unwrap();

    json!({
        "id": hex::encode(id),
        "pubkey": pubkey,
        "created_at": created_at,
        "kind": 22242,
        "tags": tags,
        "content": content,
        "sig": hex::encode(sig.to_bytes()),
    })
}

fn npub() -> String {
    let key = SigningKey::from_slice(&SECRET).unwrap();
    app::login::nostr::npub(&hex::encode(key.verifying_key().to_bytes())).unwrap()
}

async fn lightning_user(key_prefix: &str) -> laravel::Result<User> {
    let key = format!("{key_prefix}{}", "0".repeat(64 - key_prefix.len()));
    User::create_for_login(&format!("{key_prefix}@example.com"), Some(&key), None).await
}

/// The wizard page, and the challenge it put in the session.
async fn wizard(app: &Application, user: &User) -> (TestResponse, String) {
    portal_country().await.expect("the portal country");
    let page = app.get("/de/settings/link-identity").acting_as(user).await;
    let challenge = page
        .assert_inertia()
        .component("Settings/LinkIdentity")
        .equals("mode", "prove_nostr")
        .prop("challenge")
        .unwrap()
        .as_str()
        .unwrap()
        .to_owned();

    (page, challenge)
}

/// Signs the wizard's challenge with the merge intent and sends it; returns the confirm step.
async fn prove(app: &Application, user: &User) -> TestResponse {
    let (page, challenge) = wizard(app, user).await;
    let proof = app
        .post("/de/settings/link-identity/proof")
        .acting_as(user)
        .with_cookies_from(&page)
        .json(json!({ "event": signed_event(&challenge, MERGE_INTENT) }))
        .await;
    proof.assert_status(302);

    app.get("/de/settings/link-identity")
        .acting_as(user)
        .with_cookies_from(&proof)
        .await
}

/// The dashboard the confirmation redirected to, with the status it flashed.
async fn dashboard(app: &Application, user: &User, done: &TestResponse) -> TestResponse {
    app.get("/de/dashboard").acting_as(user).with_cookies_from(done).await
}

async fn confirm(app: &Application, user: &User, step: &TestResponse, form: &[(&str, &str)]) -> TestResponse {
    app.post("/de/settings/link-identity")
        .acting_as(user)
        .with_cookies_from(step)
        .from(&url("de/settings/link-identity"))
        .form(form.to_vec())
        .await
}

#[laravel::test(app = app)]
async fn a_separate_nostr_account_with_its_leadership_is_merged_in(app: Application) -> laravel::Result<()> {
    let user = lightning_user("ab").await?;
    let nostr_account = create!(User::factory() { nostr: Some(npub()) }).await?;
    let meetup = create!(Meetup::factory() { created_by: Some(nostr_account.id) }).await?;
    meetup.leaders().attach(&nostr_account).await?;
    create!(PersonalAccessToken::factory() { tokenable: &nostr_account }).await?;

    let step = prove(&app, &user).await;
    let inertia = step.assert_inertia();
    inertia
        .equals("proof.npub", npub())
        .equals("proof.willMerge", true)
        .equals("proof.loser.leaderMeetups.0", meetup.name.clone())
        .equals("proof.survivor.hasLightning", true)
        .equals("proof.nostrProfile", Value::Null);

    let done = confirm(&app, &user, &step, &[("acknowledgedBackup", "1")]).await;
    done.assert_status(302).assert_header("location", &url("de/dashboard"));
    done.assert_session_missing("merge_verified_npub");
    dashboard(&app, &user, &done)
        .await
        .assert_inertia()
        .flash("status", MERGED);

    let user = User::find(user.id).await?.unwrap();
    let meetup = Meetup::find(meetup.id).await?.unwrap();
    assert_eq!(user.nostr, Some(npub()));
    assert_eq!(meetup.created_by, Some(user.id));
    assert!(meetup.is_leader(&user).await?);
    assert!(user.lightning_retired_at.is_some());
    assert!(User::find(nostr_account.id).await?.is_none());
    assert_eq!(PersonalAccessToken::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = app)]
async fn without_another_account_the_npub_is_only_linked(app: Application) -> laravel::Result<()> {
    let user = lightning_user("cd").await?;

    let step = prove(&app, &user).await;
    step.assert_inertia()
        .equals("proof.willMerge", false)
        .equals("proof.loser", Value::Null);
    let done = confirm(&app, &user, &step, &[("acknowledgedBackup", "1")]).await;

    done.assert_status(302);
    dashboard(&app, &user, &done)
        .await
        .assert_inertia()
        .flash("status", LINKED);
    let user = User::find(user.id).await?.unwrap();
    assert_eq!(user.nostr, Some(npub()));
    assert!(user.lightning_retired_at.is_some());

    Ok(())
}

#[laravel::test(app = app)]
async fn the_backup_must_be_acknowledged(app: Application) -> laravel::Result<()> {
    let user = lightning_user("ba").await?;
    create!(User::factory() { nostr: Some(npub()) }).await?;

    let step = prove(&app, &user).await;
    confirm(&app, &user, &step, &[])
        .await
        .assert_redirect_back_with_errors(&["acknowledgedBackup"]);

    assert_eq!(User::find(user.id).await?.unwrap().nostr, None);
    assert_eq!(User::query().filter(User::nostr.eq(npub())).count().await?, 1);

    Ok(())
}

#[laravel::test(app = app)]
async fn nothing_is_merged_without_a_proof_in_the_session(app: Application) -> laravel::Result<()> {
    let victim = create!(User::factory() { nostr: Some(format!("npub1victim{}", "0".repeat(20))) }).await?;
    create!(Meetup::factory() { created_by: Some(victim.id) }).await?;
    let attacker = lightning_user("ef").await?;
    let (page, _) = wizard(&app, &attacker).await;

    confirm(&app, &attacker, &page, &[("acknowledgedBackup", "1")])
        .await
        .assert_redirect_back_with_errors(&["nostr"]);

    assert!(User::find(victim.id).await?.is_some());
    assert_eq!(User::find(attacker.id).await?.unwrap().nostr, None);

    Ok(())
}

#[laravel::test(app = app)]
async fn an_event_without_the_merge_intent_or_signature_proves_nothing(app: Application) -> laravel::Result<()> {
    let user = lightning_user("99").await?;
    let (page, challenge) = wizard(&app, &user).await;

    app.post("/de/settings/link-identity/proof")
        .acting_as(&user)
        .with_cookies_from(&page)
        .json(json!({ "event": signed_event(&challenge, "malicious: sign in to evil.example") }))
        .await
        .assert_invalid(&["nostr"])
        .assert_session_missing("merge_verified_npub");

    let mut forged = signed_event(&challenge, MERGE_INTENT);
    forged["sig"] = json!("0".repeat(128));
    app.post("/de/settings/link-identity/proof")
        .acting_as(&user)
        .with_cookies_from(&page)
        .json(json!({ "event": forged }))
        .await
        .assert_invalid(&["email"])
        .assert_session_missing("merge_verified_npub");

    Ok(())
}

#[laravel::test(app = app)]
async fn an_expired_challenge_is_refused(app: Application) -> laravel::Result<()> {
    let user = lightning_user("98").await?;
    app.freeze_second();
    let (page, challenge) = wizard(&app, &user).await;
    app.travel(301.seconds());

    app.post("/de/settings/link-identity/proof")
        .acting_as(&user)
        .with_cookies_from(&page)
        .json(json!({ "event": signed_event(&challenge, MERGE_INTENT) }))
        .await
        .assert_invalid(&["nostr"])
        .assert_session_missing("merge_nostr_challenge")
        .assert_session_missing("merge_verified_npub");

    Ok(())
}

#[laravel::test(app = app)]
async fn cancelling_drops_the_proof(app: Application) -> laravel::Result<()> {
    let user = lightning_user("97").await?;
    let step = prove(&app, &user).await;

    let cancelled = app
        .delete("/de/settings/link-identity/proof")
        .acting_as(&user)
        .with_cookies_from(&step)
        .from(&url("de/settings/link-identity"))
        .await;
    cancelled
        .assert_status(302)
        .assert_session_missing("merge_verified_npub");

    app.get("/de/settings/link-identity")
        .acting_as(&user)
        .with_cookies_from(&cancelled)
        .await
        .assert_inertia()
        .equals("proof", Value::Null);

    Ok(())
}

#[laravel::test(app = app)]
async fn the_photo_defaults_to_the_other_account_when_this_one_has_none(app: Application) -> laravel::Result<()> {
    let user = lightning_user("cd").await?;
    create!(User::factory() { nostr: Some(npub()), profile_photo_path: Some("profile-photos/incoming.jpg") }).await?;

    prove(&app, &user)
        .await
        .assert_inertia()
        .equals("proof.choices.photo", "loser")
        .equals("proof.choices.name", "survivor")
        .equals("proof.photoOptions.1.isNew", true);

    Ok(())
}

#[laravel::test(app = app)]
async fn the_picked_name_and_photo_of_the_other_account_are_applied(app: Application) -> laravel::Result<()> {
    let user = lightning_user("ab").await?;
    create!(User::factory() {
        nostr: Some(npub()),
        name: "SeppTheBitcoiner",
        profile_photo_path: Some("profile-photos/sepp.jpg"),
    })
    .await?;

    let step = prove(&app, &user).await;
    confirm(
        &app,
        &user,
        &step,
        &[("name", "loser"), ("photo", "loser"), ("acknowledgedBackup", "1")],
    )
    .await
    .assert_status(302);

    let user = User::find(user.id).await?.unwrap();
    assert_eq!(user.name, "SeppTheBitcoiner");
    assert_eq!(user.profile_photo_path.as_deref(), Some("profile-photos/sepp.jpg"));

    Ok(())
}

#[laravel::test(app = app)]
async fn an_unknown_source_keeps_the_current_value(app: Application) -> laravel::Result<()> {
    let mut user = lightning_user("ef").await?;
    laravel::model::update!(user { name: "KeepMe" }).await?;
    create!(User::factory() { nostr: Some(npub()), name: "LoserName" }).await?;

    let step = prove(&app, &user).await;
    confirm(
        &app,
        &user,
        &step,
        &[
            ("name", "evil-injection"),
            ("photo", "nostr"),
            ("acknowledgedBackup", "1"),
        ],
    )
    .await
    .assert_status(302);

    let user = User::find(user.id).await?.unwrap();
    assert_eq!(user.name, "KeepMe");
    assert_eq!(user.profile_photo_path, None);

    Ok(())
}

#[laravel::test(app = app)]
async fn the_mode_follows_the_identities_on_the_account(app: Application) -> laravel::Result<()> {
    portal_country().await?;
    let nostr_only = create!(User::factory() { nostr: Some(format!("npub1abc{}", "0".repeat(20))) }).await?;
    let both = User::create_for_login("both@example.com", Some(&"1".repeat(64)), Some("npub1both")).await?;

    for (user, mode) in [(&nostr_only, "lightning_hint"), (&both, "linked")] {
        app.get("/de/settings/link-identity")
            .acting_as(user)
            .await
            .assert_inertia()
            .component("Settings/LinkIdentity")
            .equals("mode", mode)
            .equals("challenge", Value::Null)
            .equals("seo.title", "Konten verbinden - Einstellungen");
    }
    app.get("/de/settings/link-identity")
        .await
        .assert_status(302)
        .assert_header("location", &url("login"));

    Ok(())
}
