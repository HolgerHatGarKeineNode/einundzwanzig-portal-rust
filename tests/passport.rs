//! Passport access tokens: the JWT checks and the database checks, in league/oauth2-server's order.

mod passport_fixture;

use app::http::guards::{AccessToken, PassportTokens, Rejection};
use app::models::PassportToken;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::model::update;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use passport_fixture::{Fixture, at, fixture, store_token, token_holder, while_valid};

fn tokens(fixture: &Fixture) -> PassportTokens {
    PassportTokens::from_public_key(&fixture.public_key).unwrap()
}

#[laravel::test]
async fn passport_accepts_a_php_minted_token(app: Application) -> laravel::Result<()> {
    let fixture = fixture();
    store_token(&fixture, false, false).await?;
    token_holder().await?;
    app.travel_to(while_valid(&fixture));

    let (user, token) = tokens(&fixture).authenticate(&fixture.token).await?.unwrap();

    assert_eq!(user.id, 1);
    assert_eq!(token.id, fixture.token_id);
    assert_eq!(token.client_id, fixture.client_id);
    assert_eq!(token.user_id, fixture.user_id);
    assert!(token.can("mcp:use"));
    assert!(!token.can("mcp:admin"));

    Ok(())
}

/// Passport checks the token record before the client, so a token that fails both is revoked.
#[laravel::test]
async fn passport_reports_a_revoked_token_before_a_revoked_client(app: Application) -> laravel::Result<()> {
    let fixture = fixture();
    store_token(&fixture, true, true).await?;
    token_holder().await?;
    app.travel_to(while_valid(&fixture));

    assert_eq!(
        tokens(&fixture).authenticate(&fixture.token).await?.err(),
        Some(Rejection::Revoked)
    );

    Ok(())
}

/// Postgres reads a client id in braces or without hyphens, but not as a `urn:uuid:` URN.
#[laravel::test]
async fn passport_reads_the_client_id_the_way_postgres_does(_app: Application) -> laravel::Result<()> {
    let fixture = fixture();
    store_token(&fixture, false, false).await?;
    token_holder().await?;
    let with_client = |client_id: String| AccessToken {
        client_id,
        ..tokens(&fixture).verify(&fixture.token, while_valid(&fixture)).unwrap()
    };

    for accepted in [format!("{{{}}}", fixture.client_id), fixture.client_id.replace('-', "")] {
        assert!(with_client(accepted).user().await?.is_ok());
    }
    assert_eq!(
        with_client(format!("urn:uuid:{}", fixture.client_id))
            .user()
            .await?
            .err(),
        Some(Rejection::InactiveClient)
    );

    Ok(())
}

#[laravel::test]
async fn passport_rejects_a_token_whose_user_is_gone(app: Application) -> laravel::Result<()> {
    let fixture = fixture();
    store_token(&fixture, false, false).await?;
    app.travel_to(while_valid(&fixture));

    assert_eq!(
        tokens(&fixture).authenticate(&fixture.token).await?.err(),
        Some(Rejection::UnknownUser)
    );

    Ok(())
}

#[laravel::test]
async fn passport_rejects_an_empty_subject(_app: Application) -> laravel::Result<()> {
    let fixture = fixture();
    store_token(&fixture, false, false).await?;
    token_holder().await?;

    for subject in ["", "0"] {
        let token = AccessToken {
            user_id: subject.to_owned(),
            ..tokens(&fixture).verify(&fixture.token, while_valid(&fixture)).unwrap()
        };

        assert_eq!(token.user().await?.err(), Some(Rejection::MissingSubject));
    }

    Ok(())
}

#[laravel::test]
async fn passport_rejects_a_client_credentials_token_whose_subject_is_its_client(
    _app: Application,
) -> laravel::Result<()> {
    let fixture = fixture();
    let mut client = store_token(&fixture, false, false).await?;
    let token = AccessToken {
        user_id: fixture.client_id.clone(),
        ..tokens(&fixture).verify(&fixture.token, while_valid(&fixture)).unwrap()
    };

    // A personal access client's id is no user id either, but only `client_credentials` names the client.
    assert_eq!(token.user().await?.err(), Some(Rejection::UnknownUser));

    update!(client {
        grant_types: "[\"client_credentials\"]"
    })
    .await?;
    assert_eq!(token.user().await?.err(), Some(Rejection::ClientSubject));

    Ok(())
}

#[laravel::test]
async fn passport_rejects_a_revoked_token(app: Application) -> laravel::Result<()> {
    let fixture = fixture();
    store_token(&fixture, true, false).await?;
    token_holder().await?;
    app.travel_to(while_valid(&fixture));

    assert_eq!(
        tokens(&fixture).authenticate(&fixture.token).await?.err(),
        Some(Rejection::Revoked)
    );

    Ok(())
}

#[laravel::test]
async fn passport_rejects_a_token_without_a_stored_record(app: Application) -> laravel::Result<()> {
    let fixture = fixture();
    store_token(&fixture, false, false).await?;
    token_holder().await?;
    PassportToken::find(fixture.token_id.clone())
        .await?
        .unwrap()
        .delete()
        .await?;
    app.travel_to(while_valid(&fixture));

    assert_eq!(
        tokens(&fixture).authenticate(&fixture.token).await?.err(),
        Some(Rejection::Revoked)
    );

    Ok(())
}

#[laravel::test]
async fn passport_rejects_a_token_of_a_revoked_client(app: Application) -> laravel::Result<()> {
    let fixture = fixture();
    store_token(&fixture, false, true).await?;
    token_holder().await?;
    app.travel_to(while_valid(&fixture));

    assert_eq!(
        tokens(&fixture).authenticate(&fixture.token).await?.err(),
        Some(Rejection::InactiveClient)
    );

    Ok(())
}

#[laravel::test]
async fn passport_rejects_a_token_of_an_unknown_client(app: Application) -> laravel::Result<()> {
    let fixture = fixture();
    store_token(&fixture, false, false).await?.delete().await?;
    token_holder().await?;
    app.travel_to(while_valid(&fixture));

    assert_eq!(
        tokens(&fixture).authenticate(&fixture.token).await?.err(),
        Some(Rejection::InactiveClient)
    );

    Ok(())
}

#[laravel::test]
async fn passport_rejects_a_token_of_a_client_for_another_provider(app: Application) -> laravel::Result<()> {
    let fixture = fixture();
    let mut client = store_token(&fixture, false, false).await?;
    update!(client { provider: "admins" }).await?;
    token_holder().await?;
    app.travel_to(while_valid(&fixture));

    assert_eq!(
        tokens(&fixture).authenticate(&fixture.token).await?.err(),
        Some(Rejection::InactiveClient)
    );

    Ok(())
}

#[laravel::test]
async fn passport_rejects_an_expired_token(app: Application) -> laravel::Result<()> {
    let fixture = fixture();
    store_token(&fixture, false, false).await?;
    token_holder().await?;
    app.travel_to(at(fixture.expires_at));

    assert_eq!(
        tokens(&fixture).authenticate(&fixture.token).await?.err(),
        Some(Rejection::Expired)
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
