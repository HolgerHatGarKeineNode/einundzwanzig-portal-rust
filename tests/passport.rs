use app::services::passport::{PassportTokens, Rejection};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::db;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde::Deserialize;

#[derive(Deserialize)]
struct Fixture {
    public_key: String,
    token: String,
    token_id: String,
    client_id: String,
    user_id: String,
    issued_at: f64,
    expires_at: f64,
    foreign_key_token: String,
}

fn fixture() -> Fixture {
    serde_json::from_str(include_str!("fixtures/passport_tokens.json")).unwrap()
}

fn tokens(fixture: &Fixture) -> PassportTokens {
    PassportTokens::from_public_key(&fixture.public_key).unwrap()
}

fn at(seconds: f64) -> Timestamp {
    Timestamp::from_microsecond((seconds * 1_000_000.0).round() as i64).unwrap()
}

fn while_valid(fixture: &Fixture) -> Timestamp {
    at(fixture.issued_at + 3600.0)
}

/// The two Passport tables as the PHP schema defines them; the Rust app has no migration for them yet...
async fn store_token(fixture: &Fixture, token_revoked: bool, client_revoked: bool) -> laravel::Result<()> {
    db::query!(
        "CREATE TABLE oauth_clients (
            id uuid PRIMARY KEY, owner_type varchar(255), owner_id bigint, name varchar(255) NOT NULL,
            secret varchar(255), provider varchar(255), redirect_uris text NOT NULL, grant_types text NOT NULL,
            revoked boolean NOT NULL, created_at timestamp(0), updated_at timestamp(0)
        );
        CREATE TABLE oauth_access_tokens (
            id char(80) PRIMARY KEY, user_id bigint, client_id uuid NOT NULL, name varchar(255), scopes text,
            revoked boolean NOT NULL, created_at timestamp(0), updated_at timestamp(0), expires_at timestamp(0)
        );"
    )
    .unprepared()
    .await?;

    let (client_id, token_id) = (&fixture.client_id, &fixture.token_id);
    db::query!(
        "INSERT INTO oauth_clients (id, name, provider, redirect_uris, grant_types, revoked)
        VALUES (CAST({client_id} AS uuid), 'spike personal', 'users', '[]', '[\"personal_access\"]', {client_revoked})"
    )
    .insert()
    .await?;
    db::query!(
        "INSERT INTO oauth_access_tokens (id, user_id, client_id, name, scopes, revoked)
        VALUES ({token_id}, 1, CAST({client_id} AS uuid), 'spike', '[\"mcp:use\"]', {token_revoked})"
    )
    .insert()
    .await?;

    Ok(())
}

#[laravel::test]
async fn passport_accepts_a_php_minted_token(app: Application) -> laravel::Result<()> {
    let fixture = fixture();
    store_token(&fixture, false, false).await?;
    app.travel_to(while_valid(&fixture));

    let token = tokens(&fixture).validate(&fixture.token).await?.unwrap();

    assert_eq!(token.id, fixture.token_id);
    assert_eq!(token.client_id, fixture.client_id);
    assert_eq!(token.user_id, fixture.user_id);
    assert!(token.can("mcp:use"));
    assert!(!token.can("mcp:admin"));

    Ok(())
}

#[laravel::test]
async fn passport_rejects_a_revoked_token(app: Application) -> laravel::Result<()> {
    let fixture = fixture();
    store_token(&fixture, true, false).await?;
    app.travel_to(while_valid(&fixture));

    assert_eq!(
        tokens(&fixture).validate(&fixture.token).await?,
        Err(Rejection::Revoked)
    );

    Ok(())
}

#[laravel::test]
async fn passport_rejects_a_token_without_a_stored_record(app: Application) -> laravel::Result<()> {
    let fixture = fixture();
    store_token(&fixture, false, false).await?;
    let token_id = &fixture.token_id;
    db::query!("DELETE FROM oauth_access_tokens WHERE id = {token_id}")
        .delete()
        .await?;
    app.travel_to(while_valid(&fixture));

    assert_eq!(
        tokens(&fixture).validate(&fixture.token).await?,
        Err(Rejection::Revoked)
    );

    Ok(())
}

#[laravel::test]
async fn passport_rejects_a_token_of_a_revoked_client(app: Application) -> laravel::Result<()> {
    let fixture = fixture();
    store_token(&fixture, false, true).await?;
    app.travel_to(while_valid(&fixture));

    assert_eq!(
        tokens(&fixture).validate(&fixture.token).await?,
        Err(Rejection::InactiveClient)
    );

    Ok(())
}

#[laravel::test]
async fn passport_rejects_a_token_of_an_unknown_client(app: Application) -> laravel::Result<()> {
    let fixture = fixture();
    store_token(&fixture, false, false).await?;
    db::query!("DELETE FROM oauth_clients").delete().await?;
    app.travel_to(while_valid(&fixture));

    assert_eq!(
        tokens(&fixture).validate(&fixture.token).await?,
        Err(Rejection::InactiveClient)
    );

    Ok(())
}

#[laravel::test]
async fn passport_rejects_a_token_of_a_client_for_another_provider(app: Application) -> laravel::Result<()> {
    let fixture = fixture();
    store_token(&fixture, false, false).await?;
    db::query!("UPDATE oauth_clients SET provider = 'admins'")
        .update()
        .await?;
    app.travel_to(while_valid(&fixture));

    assert_eq!(
        tokens(&fixture).validate(&fixture.token).await?,
        Err(Rejection::InactiveClient)
    );

    Ok(())
}

#[laravel::test]
async fn passport_rejects_an_expired_token(app: Application) -> laravel::Result<()> {
    let fixture = fixture();
    store_token(&fixture, false, false).await?;
    app.travel_to(at(fixture.expires_at));

    assert_eq!(
        tokens(&fixture).validate(&fixture.token).await?,
        Err(Rejection::Expired)
    );

    Ok(())
}

#[test]
fn passport_accepts_a_token_until_the_microsecond_it_expires() {
    let fixture = fixture();
    let last_valid = Timestamp::from_microsecond(at(fixture.expires_at).as_microsecond() - 1).unwrap();

    assert!(tokens(&fixture).verify(&fixture.token, last_valid).is_ok());
    assert_eq!(
        tokens(&fixture).verify(&fixture.token, at(fixture.expires_at)),
        Err(Rejection::Expired)
    );
}

#[test]
fn passport_rejects_a_token_before_its_issue_time() {
    let fixture = fixture();

    assert_eq!(
        tokens(&fixture).verify(&fixture.token, at(fixture.issued_at - 1.0)),
        Err(Rejection::NotYetValid)
    );
}

#[test]
fn passport_rejects_a_token_signed_with_another_key() {
    let fixture = fixture();

    assert_eq!(
        tokens(&fixture).verify(&fixture.foreign_key_token, while_valid(&fixture)),
        Err(Rejection::InvalidSignature)
    );
}

#[test]
fn passport_rejects_a_token_whose_claims_were_altered() {
    let fixture = fixture();
    let [header, claims, signature]: [&str; 3] = fixture.token.split('.').collect::<Vec<_>>().try_into().unwrap();
    let claims = String::from_utf8(URL_SAFE_NO_PAD.decode(claims).unwrap()).unwrap();
    let altered = URL_SAFE_NO_PAD.encode(claims.replace("\"sub\":\"1\"", "\"sub\":\"2\""));
    assert_ne!(altered, URL_SAFE_NO_PAD.encode(&claims));

    assert_eq!(
        tokens(&fixture).verify(&format!("{header}.{altered}.{signature}"), while_valid(&fixture)),
        Err(Rejection::InvalidSignature)
    );
}

#[test]
fn passport_rejects_an_unsigned_token() {
    let fixture = fixture();
    let claims = fixture.token.split('.').nth(1).unwrap();
    let header = URL_SAFE_NO_PAD.encode(r#"{"typ":"JWT","alg":"none"}"#);

    assert_eq!(
        tokens(&fixture).verify(&format!("{header}.{claims}."), while_valid(&fixture)),
        Err(Rejection::Malformed)
    );
}
