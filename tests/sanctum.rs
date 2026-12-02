mod support;

use app::models::{PersonalAccessToken, User};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

async fn token_for(user: &User, secret: &str) -> laravel::Result<PersonalAccessToken> {
    create!(PersonalAccessToken::factory() {
        tokenable: user,
        token: PersonalAccessToken::hash(secret),
    })
    .await
}

#[laravel::test]
async fn a_sanctum_token_authenticates_its_user(app: Application) -> laravel::Result<()> {
    support::create_php_tables().await?;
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
async fn a_token_without_its_id_is_found_by_hash(app: Application) -> laravel::Result<()> {
    support::create_php_tables().await?;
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
    support::create_php_tables().await?;
    let token = token_for(&User::factory().create().await?, "s3cret").await?;

    app.get("/api/user")
        .token(format!("{}|wrong", token.id))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn another_tokens_id_is_rejected(app: Application) -> laravel::Result<()> {
    support::create_php_tables().await?;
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
    support::create_php_tables().await?;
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
    support::create_php_tables().await?;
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
    support::create_php_tables().await?;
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
    support::create_php_tables().await?;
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
    support::create_php_tables().await?;
    let token = token_for(&User::factory().create().await?, "0").await?;

    app.get("/api/user")
        .token(format!("{}|0", token.id))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn a_request_without_a_token_is_rejected(app: Application) -> laravel::Result<()> {
    support::create_php_tables().await?;

    app.get("/api/user")
        .await
        .assert_unauthorized()
        .assert_json(json!({ "message": "Unauthenticated." }));

    Ok(())
}
