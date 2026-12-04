use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;

/// A Laravel Passport (v13) OAuth client from the PHP app's `oauth_clients`.
#[model(table = "oauth_clients")]
pub struct PassportClient {
    pub id: Uuid,
    pub name: String,
    /// The bcrypt hash of a confidential client's secret; public clients have none.
    pub secret: Option<String>,
    pub provider: Option<String>,
    pub redirect_uris: String,
    /// A JSON list such as `["personal_access"]`.
    pub grant_types: String,
    pub revoked: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

impl PassportClient {
    /// Passport's `redirect_uris` accessor: the JSON list, or none when the column is empty.
    pub fn redirect_uri_list(&self) -> Vec<String> {
        if self.redirect_uris.is_empty() {
            return Vec::new();
        }
        serde_json::from_str(&self.redirect_uris).unwrap_or_default()
    }

    /// `confidential()`: the client has a secret.
    pub fn is_confidential(&self) -> bool {
        self.secret.as_deref().is_some_and(|secret| !secret.is_empty())
    }

    /// Passport's `hasGrantType`. A list that does not decode makes PHP throw, so it counts as
    /// having every grant, which only ever rejects a token.
    pub fn has_grant_type(&self, grant_type: &str) -> bool {
        serde_json::from_str::<Vec<String>>(&self.grant_types).map_or(true, |grant_types| {
            grant_types.iter().any(|granted| granted == grant_type)
        })
    }
}

#[factory(PassportClient)]
pub struct PassportClientFactory;

impl PassportClientFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<PassportClient> {
        create!(PassportClient {
            name: "personal",
            provider: "users",
            redirect_uris: "[]",
            grant_types: "[\"personal_access\"]",
            revoked: false,
        })
    }
}
