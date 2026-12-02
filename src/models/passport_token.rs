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
