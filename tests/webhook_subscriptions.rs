use app::models::{PersonalAccessToken, User, WebhookSubscription};
use laravel::crypt;
use laravel::model::create;
use laravel::testing::prelude::*;

/// A documentation address: public to the SSRF guard, and an IP literal needs no DNS.
const HOOK: &str = "https://203.0.113.10/hook";

async fn token(user: &User) -> laravel::Result<String> {
    let secret = laravel::str::uuid().to_string();
    let token = create!(PersonalAccessToken::factory() {
        tokenable: user,
        token: PersonalAccessToken::hash(&secret),
    })
    .await?;

    Ok(format!("{}|{secret}", token.id))
}

#[laravel::test]
async fn a_new_subscription_waits_for_the_board_and_shows_its_secret_once(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;

    let response = app
        .post("/api/webhook-subscriptions")
        .token(token(&owner).await?)
        .json(json!({ "url": HOOK, "resources": ["meetup-event"] }))
        .await;

    response.assert_created();
    let data = &response.json()["data"];
    let secret = data["secret"].as_str().expect("the secret is in the answer").to_owned();
    assert_eq!(secret.len(), 64);
    assert_eq!(
        (
            data["status"].clone(),
            data["active"].clone(),
            data["reveal_secret"].clone()
        ),
        (json!("pending"), json!(true), json!(false))
    );
    let stored = WebhookSubscription::find(data["id"].as_i64().unwrap()).await?.unwrap();
    assert_ne!(stored.secret, secret);
    assert_eq!(crypt::decrypt_string(&stored.secret)?, secret);
    assert_eq!((stored.user_id, stored.approved_at), (owner.id, None));

    let listed = app.get("/api/webhook-subscriptions").token(token(&owner).await?).await;
    listed.assert_ok();
    assert_eq!(listed.json()["data"][0]["id"], data["id"]);
    assert!(listed.json()["data"][0].get("secret").is_none());

    Ok(())
}

#[laravel::test]
async fn the_target_must_be_a_public_https_url(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let bearer = token(&owner).await?;

    for (url, message) in [
        ("http://203.0.113.10/hook", "The url must use https."),
        (
            "https://127.0.0.1/hook",
            "The url must resolve to a public, routable address.",
        ),
        ("not a url", "The url must be a valid URL."),
    ] {
        app.post("/api/webhook-subscriptions")
            .token(bearer.clone())
            .json(json!({ "url": url, "resources": ["meetup"] }))
            .await
            .assert_unprocessable()
            .assert_exact_json(json!({ "message": message, "errors": { "url": [message] } }));
    }
    app.post("/api/webhook-subscriptions")
        .token(bearer)
        .json(json!({ "url": HOOK, "resources": ["city"] }))
        .await
        .assert_unprocessable()
        .assert_exact_json(json!({
            "message": "The selected resources.0 is invalid.",
            "errors": { "resources.0": ["The selected resources.0 is invalid."] }
        }));
    assert_eq!(WebhookSubscription::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn the_owner_changes_only_what_they_send_and_resuming_clears_the_failures(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let subscription = create!(WebhookSubscription::factory() {
        user_id: owner.id,
        url: HOOK,
        secret: crypt::encrypt_string("plain")?,
        active: false,
        consecutive_failures: 10,
        disabled_at: Some(laravel::now()),
        approved_at: Some(laravel::now()),
    })
    .await?;
    let path = format!("/api/webhook-subscriptions/{}", subscription.id);

    app.patch(&path)
        .token(token(&stranger).await?)
        .json(json!({ "active": true }))
        .await
        .assert_forbidden()
        .assert_json(json!({ "message": "This action is unauthorized." }));

    let response = app
        .patch(&path)
        .token(token(&owner).await?)
        .json(json!({ "active": true }))
        .await;
    response.assert_ok();
    assert_eq!(response.json()["data"]["status"], json!("active"));
    let fresh = WebhookSubscription::find(subscription.id).await?.unwrap();
    assert_eq!(
        (fresh.active, fresh.consecutive_failures, fresh.disabled_at, fresh.url),
        (true, 0, None, HOOK.to_owned())
    );

    let revealed = app
        .patch(&path)
        .token(token(&owner).await?)
        .json(json!({ "reveal_secret": true }))
        .await;
    revealed.assert_ok();
    assert_eq!(revealed.json()["data"]["secret"], json!("plain"));

    Ok(())
}

/// P8-3: the board approves a target, so the PHP app's keeping the approval for a new URL let an approved
/// subscription deliver anywhere.
#[laravel::test]
async fn a_new_url_sends_an_approved_subscription_back_to_the_board(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let subscription = create!(WebhookSubscription::factory() {
        user_id: owner.id,
        url: HOOK,
        approved_at: Some(laravel::now()),
    })
    .await?;
    let path = format!("/api/webhook-subscriptions/{}", subscription.id);

    let same = app
        .patch(&path)
        .token(token(&owner).await?)
        .json(json!({ "url": HOOK, "resources": ["meetup"] }))
        .await;
    same.assert_ok();
    assert_eq!(same.json()["data"]["status"], json!("active"));

    let moved = app
        .patch(&path)
        .token(token(&owner).await?)
        .json(json!({ "url": "https://203.0.113.11/hook" }))
        .await;
    moved.assert_ok();
    assert_eq!(moved.json()["data"]["status"], json!("pending"));
    let fresh = WebhookSubscription::find(subscription.id).await?.unwrap();
    assert_eq!(
        (fresh.url.as_str(), fresh.approved_at),
        ("https://203.0.113.11/hook", None)
    );

    Ok(())
}

#[laravel::test]
async fn only_the_owner_deletes_a_subscription(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let subscription = create!(WebhookSubscription::factory() { user_id: owner.id }).await?;
    let path = format!("/api/webhook-subscriptions/{}", subscription.id);

    app.delete(&path)
        .token(token(&stranger).await?)
        .await
        .assert_forbidden();
    app.delete(&path).token(token(&owner).await?).await.assert_status(204);
    assert!(WebhookSubscription::find(subscription.id).await?.is_none());
    app.get("/api/webhook-subscriptions").await.assert_status(401);

    Ok(())
}
