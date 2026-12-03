use app::models::{PersonalAccessToken, User};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};

async fn token_for(user: &User, secret: &str) -> laravel::Result<PersonalAccessToken> {
    create!(PersonalAccessToken::factory() {
        tokenable: user,
        token: PersonalAccessToken::hash(secret),
    })
    .await
}

#[laravel::test]
async fn a_sanctum_token_authenticates_its_user(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { name: "Satoshi Nakamoto", is_lecturer: true }).await?;
    let token = token_for(&user, "s3cret").await?;

    app.get("/api/user")
        .token(format!("{}|s3cret", token.id))
        .await
        .assert_ok()
        .assert_header("cache-control", "no-store, private")
        .assert_json(json!({
            "id": user.id,
            "name": "Satoshi Nakamoto",
            "email": null,
            "nostr": null,
            "is_lecturer": true,
            "is_leader": false,
            "avatar": "https://ui-avatars.com/api/?name=S+N&color=7F9CF5&background=EBF4FF",
        }));

    let token = PersonalAccessToken::find(token.id).await?.unwrap();
    assert!(token.last_used_at.is_some());

    Ok(())
}

#[laravel::test]
async fn the_token_holder_renames_themselves_and_gets_the_profile_back(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { name: "Old Name", is_lecturer: true }).await?;
    let other = create!(User::factory() { name: "Bystander" }).await?;
    let bearer = format!("{}|s3cret", token_for(&user, "s3cret").await?.id);

    app.patch("/api/user")
        .token(bearer.clone())
        .json(json!({ "name": "  New Name  ", "is_lecturer": false }))
        .await
        .assert_ok()
        .assert_json(json!({ "id": user.id, "name": "New Name", "is_lecturer": true, "is_leader": false }));

    assert_eq!(User::find_or_fail(user.id).await?.name, "New Name");
    assert_eq!(User::find_or_fail(other.id).await?.name, "Bystander");

    for (body, message) in [
        (json!({ "name": "" }), "The name field is required."),
        (json!({}), "The name field is required."),
        (json!({ "name": 42 }), "The name field must be a string."),
        (
            json!({ "name": "x".repeat(256) }),
            "The name field must not be greater than 255 characters.",
        ),
    ] {
        app.patch("/api/user")
            .token(bearer.clone())
            .json(body)
            .await
            .assert_unprocessable()
            .assert_json(json!({ "errors": { "name": [message] } }));
    }
    assert_eq!(User::find_or_fail(user.id).await?.name, "New Name");

    app.patch("/api/user")
        .json(json!({ "name": "Nobody" }))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn a_token_without_its_id_is_found_by_hash(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    token_for(&user, "s3cret").await?;

    app.get("/api/user")
        .token("s3cret")
        .await
        .assert_ok()
        .assert_json(json!({ "id": user.id }));

    Ok(())
}

#[laravel::test]
async fn a_wrong_secret_is_rejected(app: Application) -> laravel::Result<()> {
    let token = token_for(&User::factory().create().await?, "s3cret").await?;

    app.get("/api/user")
        .token(format!("{}|wrong", token.id))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn another_tokens_id_is_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let first = token_for(&user, "first").await?;
    token_for(&user, "second").await?;

    app.get("/api/user")
        .token(format!("{}|second", first.id))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn an_expired_token_is_rejected(app: Application) -> laravel::Result<()> {
    let mut token = token_for(&User::factory().create().await?, "s3cret").await?;
    update!(token {
        expires_at: laravel::now().minus(1.minute())
    })
    .await?;

    app.get("/api/user")
        .token(format!("{}|s3cret", token.id))
        .await
        .assert_unauthorized();

    let token = PersonalAccessToken::find(token.id).await?.unwrap();
    assert!(token.last_used_at.is_none());

    Ok(())
}

#[laravel::test]
async fn a_token_that_has_not_expired_yet_is_accepted(app: Application) -> laravel::Result<()> {
    let mut token = token_for(&User::factory().create().await?, "s3cret").await?;
    update!(token {
        expires_at: laravel::now().plus(1.minute())
    })
    .await?;

    app.get("/api/user")
        .token(format!("{}|s3cret", token.id))
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn a_token_whose_user_is_gone_is_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = token_for(&user, "s3cret").await?;
    user.delete().await?;

    app.get("/api/user")
        .token(format!("{}|s3cret", token.id))
        .await
        .assert_unauthorized();

    Ok(())
}

/// Sanctum takes the part before `|` as an id only when it is all digits (`ctype_digit`), so a
/// signed id is no id at all, although Rust's integer parsing would accept it.
#[laravel::test]
async fn a_token_with_a_signed_id_is_rejected(app: Application) -> laravel::Result<()> {
    let token = token_for(&User::factory().create().await?, "s3cret").await?;

    app.get("/api/user")
        .token(format!("+{}|s3cret", token.id))
        .await
        .assert_unauthorized();

    Ok(())
}

/// PHP's `empty("0")` is true, so Sanctum rejects a token whose secret is `0`.
#[laravel::test]
async fn a_secret_of_zero_is_rejected(app: Application) -> laravel::Result<()> {
    let token = token_for(&User::factory().create().await?, "0").await?;

    app.get("/api/user")
        .token(format!("{}|0", token.id))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn a_request_without_a_token_is_rejected(app: Application) -> laravel::Result<()> {
    app.get("/api/user")
        .await
        .assert_unauthorized()
        .assert_json(json!({ "message": "Unauthenticated." }));

    Ok(())
}

/// Laravel's `bearerToken()` takes what follows the last `Bearer ` and stops at the first comma.
#[laravel::test]
async fn the_token_is_read_the_way_laravel_reads_the_header(app: Application) -> laravel::Result<()> {
    let token = token_for(&User::factory().create().await?, "s3cret").await?;
    let bearer = format!("Bearer {}|s3cret", token.id);

    // The last `Bearer ` counts, as PHP's `strripos` finds it.
    for header in [
        format!("{bearer}, parity"),
        format!("Basic dXNlcjpwYXNz, {bearer}"),
        format!("Bearer stale, {bearer}"),
    ] {
        app.get("/api/user").header("authorization", header).await.assert_ok();
    }

    // The second space becomes part of the token, so the id no longer parses.
    app.get("/api/user")
        .header("authorization", format!("Bearer  {}|s3cret", token.id))
        .await
        .assert_unauthorized();

    Ok(())
}

fn app_with_a_one_hour_expiration() -> Application {
    app::testing::configure().with_env("SANCTUM_EXPIRATION", "60").create()
}

#[laravel::test(app = app_with_a_one_hour_expiration)]
async fn the_expiration_setting_limits_a_tokens_age(app: Application) -> laravel::Result<()> {
    // A whole second, because `created_at` is a `timestamp(0)` column.
    let created_at: Timestamp = "2026-12-02T12:00:00Z".parse()?;
    app.travel_to(created_at);
    let token = token_for(&User::factory().create().await?, "s3cret").await?;
    let secret = format!("{}|s3cret", token.id);

    app.travel_to(created_at + 59.minutes() + 59.seconds());
    app.get("/api/user").token(&secret).await.assert_ok();

    app.travel_to(created_at + 1.hour());
    app.get("/api/user").token(&secret).await.assert_unauthorized();

    Ok(())
}

fn app_with_ciphersweet() -> Application {
    app::testing::configure()
        .with_env(
            "CIPHERSWEET_KEY",
            "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
        )
        .create()
}

/// CipherSweet's `saving` observer encrypts the row afresh on every save, as the PHP app does.
#[laravel::test(app = app_with_ciphersweet)]
async fn a_rename_stores_fresh_ciphertexts_of_the_same_email_and_key(app: Application) -> laravel::Result<()> {
    let user = User::create_for_login("satoshi@example.org", Some("02abcdef"), None).await?;
    let bearer = format!("{}|s3cret", token_for(&user, "s3cret").await?.id);

    app.patch("/api/user")
        .token(bearer)
        .json(json!({ "name": "Satoshi" }))
        .await
        .assert_ok()
        .assert_json(json!({ "name": "Satoshi", "email": "satoshi@example.org" }));

    let renamed = User::find_or_fail(user.id).await?;
    assert_ne!(renamed.email, user.email);
    assert_ne!(renamed.public_key, user.public_key);
    assert_eq!(renamed.email_address().await?.as_deref(), Some("satoshi@example.org"));
    assert_eq!(renamed.public_key_plaintext().await?.as_deref(), Some("02abcdef"));

    Ok(())
}
