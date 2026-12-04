use laravel::db::Builder;
use laravel::model::{Faker, IntoCreate, MorphRelation, MorphTo, MorphType, create, factory, model, morph};
use laravel::time::{Dates, ExactDuration, Timestamp};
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

    /// Sanctum's `can`: the token holds `*` or the ability. Abilities that do not decode as a list
    /// grant nothing (PHP throws there).
    pub fn can(&self, ability: &str) -> bool {
        self.abilities
            .as_deref()
            .and_then(|abilities| serde_json::from_str::<Vec<serde_json::Value>>(abilities).ok())
            .is_some_and(|abilities| abilities.iter().any(|granted| granted == "*" || granted == ability))
    }

    /// Sanctum's `createToken($name)` with every ability: the bearer `<id>|<secret>`, shown once.
    /// The secret is 40 random letters and digits plus their CRC32, without a prefix (the PHP app
    /// sets no `sanctum.token_prefix`).
    pub async fn issue(user: &User, name: &str) -> laravel::Result<String> {
        let entropy = laravel::str::random(40);
        let secret = format!("{entropy}{:08x}", crc32fast::hash(entropy.as_bytes()));
        let token = create!(PersonalAccessToken {
            tokenable: user,
            name: name,
            token: Self::hash(&secret),
            abilities: "[\"*\"]",
        })
        .await?;

        Ok(format!("{}|{secret}", token.id))
    }

    /// The PHP app's `createDeviceToken`: one token per device name, the old one revoked.
    pub async fn issue_for_device(user: &User, device: &str) -> laravel::Result<String> {
        Self::of(user).filter(Self::name.eq(device)).delete().await?;

        Self::issue(user, device).await
    }

    /// `$user->tokens()`.
    pub fn of(user: &User) -> Builder<Self> {
        Self::query().has_where(Self::tokenable.of::<User>(), User::id.eq(user.id))
    }

    pub fn hash(secret: &str) -> String {
        hex::encode(Sha256::digest(secret))
    }

    /// Sanctum's `isValidAccessToken` dates: past `expires_at`, or created longer than `expiration`
    /// ago. A token without `created_at` counts as expired once an expiration is configured.
    pub fn is_expired(&self, expiration: Option<ExactDuration>) -> bool {
        let too_old = expiration.is_some_and(|expiration| {
            self.created_at
                .is_none_or(|created_at| created_at <= laravel::now().timestamp() - *expiration)
        });

        too_old || self.expires_at.as_ref().is_some_and(Dates::is_past)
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
