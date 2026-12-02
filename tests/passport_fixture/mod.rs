//! The token PHP's Passport minted for the tests, and the records it stored for it.

use app::models::{PassportClient, PassportToken, User};
use laravel::model::create;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::Deserialize;

/// Each test crate reads only some of the fields.
#[allow(dead_code)]
#[derive(Deserialize)]
pub struct Fixture {
    pub public_key: String,
    pub token: String,
    pub token_id: String,
    pub client_id: String,
    pub user_id: String,
    pub issued_at: f64,
    pub expires_at: f64,
    pub foreign_key_token: String,
}

pub fn fixture() -> Fixture {
    serde_json::from_str(include_str!("../fixtures/passport_tokens.json")).unwrap()
}

pub fn at(seconds: f64) -> Timestamp {
    Timestamp::from_microsecond((seconds * 1_000_000.0).round() as i64).unwrap()
}

pub fn while_valid(fixture: &Fixture) -> Timestamp {
    at(fixture.issued_at + 3600.0)
}

/// The fixture's client and token record, as the PHP app stored them when it minted the token.
pub async fn store_token(
    fixture: &Fixture,
    token_revoked: bool,
    client_revoked: bool,
) -> laravel::Result<PassportClient> {
    let client = create!(PassportClient::factory() {
        id: Uuid::parse_str(&fixture.client_id).unwrap(),
        revoked: client_revoked,
    })
    .await?;
    create!(PassportToken::factory() {
        id: fixture.token_id.clone(),
        user_id: 1,
        client_id: client.id,
        scopes: "[\"mcp:use\"]",
        revoked: token_revoked,
    })
    .await?;

    Ok(client)
}

/// The fixture token names user 1 as its subject.
pub async fn token_holder() -> laravel::Result<User> {
    create!(User::factory() { id: 1 }).await
}
