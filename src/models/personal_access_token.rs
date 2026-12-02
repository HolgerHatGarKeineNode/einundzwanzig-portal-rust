use laravel::model::{Faker, IntoCreate, MorphRelation, MorphTo, MorphType, create, factory, model, morph};
use laravel::time::{Dates, Timestamp};
use sha2::{Digest, Sha256};

use crate::models::User;

/// The models that may hold a Sanctum token; in the PHP app only `User` uses `HasApiTokens`.
#[morph]
pub enum Tokenable {
    User(User),
}

/// A Sanctum personal access token (laravel/sanctum v4), stored as the SHA-256 of its secret.
#[model]
pub struct PersonalAccessToken {
    pub id: i64,
    pub tokenable_type: MorphType<Tokenable>,
    pub tokenable_id: i64,
    pub name: String,
    #[serde(skip)]
    pub token: String,
    pub abilities: Option<String>,
    pub last_used_at: Option<Timestamp>,
    pub expires_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[morph_to]
    pub tokenable: MorphTo<Tokenable>,
}

impl PersonalAccessToken {
    /// Sanctum's `findToken`: `<id>|<secret>` matches id and hash, a bare token its hash alone.
    /// Like Sanctum's `supportsTokens`, a token whose user is gone matches nothing.
    pub async fn find_by_bearer(bearer: &str) -> laravel::Result<Option<Self>> {
        let query = Self::query().has(Self::tokenable.of::<User>()).with(Self::tokenable);

        match bearer.split_once('|') {
            Some((id, secret)) => {
                let Ok(id) = id.parse::<i64>() else {
                    return Ok(None);
                };

                query
                    .filter(Self::id.eq(id) & Self::token.eq(Self::hash(secret)))
                    .first()
                    .await
            }
            None => query.filter(Self::token.eq(Self::hash(bearer))).first().await,
        }
    }

    pub fn hash(secret: &str) -> String {
        hex::encode(Sha256::digest(secret))
    }

    pub fn is_expired(&self) -> bool {
        self.expires_at.as_ref().is_some_and(Dates::is_past)
    }
}

#[factory(PersonalAccessToken)]
pub struct PersonalAccessTokenFactory;

impl PersonalAccessTokenFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<PersonalAccessToken> {
        create!(PersonalAccessToken {
            tokenable: User::factory(),
            name: "test-device",
            token: PersonalAccessToken::hash("secret"),
            abilities: "[\"*\"]",
        })
    }
}
