use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;

/// The database record of a Passport access token, keyed by the token's `jti`.
#[model(table = "oauth_access_tokens")]
pub struct PassportToken {
    pub id: String,
    pub user_id: Option<i64>,
    pub client_id: Uuid,
    pub name: Option<String>,
    pub scopes: Option<String>,
    pub revoked: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
    pub expires_at: Option<Timestamp>,
}

#[factory(PassportToken)]
pub struct PassportTokenFactory;

impl PassportTokenFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<PassportToken> {
        create!(PassportToken {
            id: fake.unique().slug(),
            client_id: laravel::str::uuid7(),
            scopes: "[]",
            revoked: false,
        })
    }
}

/// An authorization code's record in `oauth_auth_codes`. The code the client holds is the
/// encrypted payload; this row only tells whether it was spent.
#[model(table = "oauth_auth_codes")]
pub struct PassportAuthCode {
    pub id: String,
    pub user_id: i64,
    pub client_id: Uuid,
    pub scopes: Option<String>,
    pub revoked: bool,
    pub expires_at: Option<Timestamp>,
}

/// A refresh token's record in `oauth_refresh_tokens`, keyed like the encrypted token's
/// `refresh_token_id`.
#[model(table = "oauth_refresh_tokens")]
pub struct PassportRefreshToken {
    pub id: String,
    pub access_token_id: String,
    pub revoked: bool,
    pub expires_at: Option<Timestamp>,
}

/// A device code's record in `oauth_device_codes`; the client polls with its `id`.
#[model(table = "oauth_device_codes")]
pub struct PassportDeviceCode {
    pub id: String,
    pub user_id: Option<i64>,
    pub client_id: Uuid,
    pub user_code: String,
    pub scopes: String,
    pub revoked: bool,
    pub user_approved_at: Option<Timestamp>,
    pub last_polled_at: Option<Timestamp>,
    pub expires_at: Option<Timestamp>,
}
