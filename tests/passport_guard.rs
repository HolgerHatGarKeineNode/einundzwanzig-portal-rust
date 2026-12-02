//! The Passport guard and the public key it is built from.

mod passport_fixture;

use app::http::guards::PassportTokens;
use laravel::auth::RequestGuard;
use laravel::http::Request;
use laravel::testing::prelude::*;
use passport_fixture::{fixture, store_token, token_holder, while_valid};

fn app_with_public_key(public_key: &str) -> Application {
    app::testing::configure()
        .with_env("PASSPORT_PUBLIC_KEY", public_key)
        .create()
}

fn app_with_the_fixture_key() -> Application {
    app_with_public_key(&fixture().public_key)
}

fn app_with_a_broken_key() -> Application {
    app_with_public_key("not a key")
}

fn bearer_request(token: &str) -> Request {
    Request::from_http(
        laravel::axum::extract::Request::builder()
            .header("authorization", format!("Bearer {token}"))
            .body(laravel::axum::body::Body::empty())
            .unwrap(),
    )
}

#[laravel::test(app = app_with_the_fixture_key)]
async fn the_passport_guard_resolves_the_token_holder(app: Application) -> laravel::Result<()> {
    let fixture = fixture();
    store_token(&fixture, false, false).await?;
    token_holder().await?;
    app.travel_to(while_valid(&fixture));
    let guard = laravel::resolve::<PassportTokens>().await?;

    let user = guard.user(&bearer_request(&fixture.token)).await?;

    assert_eq!(user.map(|user| user.id), Some(1));
    assert!(guard.user(&bearer_request("not-a-token")).await?.is_none());

    Ok(())
}

#[laravel::test(app = app_with_a_broken_key)]
async fn the_passport_guard_is_not_built_from_a_broken_key(_app: Application) -> laravel::Result<()> {
    assert!(laravel::resolve::<PassportTokens>().await.is_err());

    Ok(())
}

/// An empty variable falls back to `storage/oauth-public.key`, which the test base path lacks.
fn app_without_a_key() -> Application {
    app_with_public_key("")
}

/// A key file in a storage directory of its own, the way `passport:keys` writes it.
fn app_with_a_key_file() -> Application {
    let base_path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("passport-key-file");
    std::fs::create_dir_all(base_path.join("storage")).unwrap();
    std::fs::write(base_path.join("storage/oauth-public.key"), fixture().public_key).unwrap();

    app::testing::configure()
        .with_env("PASSPORT_PUBLIC_KEY", "")
        .with_env("APP_BASE_PATH", base_path.to_string_lossy())
        .create()
}

/// A `.env` holds the PEM on one line, with `\n` for each line break, as Passport documents.
fn app_with_an_escaped_key() -> Application {
    app_with_public_key(&fixture().public_key.replace('\n', "\\n"))
}

#[laravel::test(app = app_without_a_key)]
async fn the_passport_guard_is_not_built_without_a_key(_app: Application) -> laravel::Result<()> {
    assert!(laravel::resolve::<PassportTokens>().await.is_err());

    Ok(())
}

#[laravel::test(app = app_with_a_key_file)]
async fn the_passport_guard_reads_the_key_file_when_the_variable_is_empty(app: Application) -> laravel::Result<()> {
    assert_the_guard_accepts_the_fixture_token(&app).await
}

#[laravel::test(app = app_with_an_escaped_key)]
async fn the_passport_guard_unescapes_line_breaks_in_the_variable(app: Application) -> laravel::Result<()> {
    assert_the_guard_accepts_the_fixture_token(&app).await
}

async fn assert_the_guard_accepts_the_fixture_token(app: &Application) -> laravel::Result<()> {
    let fixture = fixture();
    store_token(&fixture, false, false).await?;
    token_holder().await?;
    app.travel_to(while_valid(&fixture));
    let guard = laravel::resolve::<PassportTokens>().await?;

    assert_eq!(
        guard.user(&bearer_request(&fixture.token)).await?.map(|user| user.id),
        Some(1)
    );

    Ok(())
}
