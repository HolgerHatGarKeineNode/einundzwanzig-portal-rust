use jsonwebtoken::errors::ErrorKind;
use jsonwebtoken::{Algorithm, DecodingKey, Validation};
use laravel::auth::RequestGuard;
use laravel::config::Section;
use laravel::container::singleton;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::Deserialize;

use crate::config::services::PassportConfig;
use crate::models::{PassportClient, PassportToken, User};
use crate::php;

/// The user provider Passport's `api` guard authenticates against.
const USER_PROVIDER: &str = "users";

#[derive(Debug, thiserror::Error)]
#[error("the Passport public key is not a valid RSA PEM key")]
pub struct InvalidPublicKey(#[source] jsonwebtoken::errors::Error);

/// Why a bearer token does not authenticate anyone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejection {
    Malformed,
    InvalidSignature,
    NotYetValid,
    Expired,
    Revoked,
    InactiveClient,
    /// The `sub` claim is empty in PHP's sense: `""` or `"0"`.
    MissingSubject,
    /// A `client_credentials` token, whose subject is its client rather than a user.
    ClientSubject,
    UnknownUser,
}

/// A Passport access token whose signature and validity window checked out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessToken {
    pub id: String,
    pub client_id: String,
    pub user_id: String,
    pub scopes: Vec<String>,
}

/// Laravel Passport's (v13) `api` guard over the PHP app's OAuth tables, so access tokens issued
/// there authenticate here. Stands in for an OAuth server, which the framework does not have
/// (authentication.md offers the session guard and custom `RequestGuard`s, "Stateless authentication").
pub struct PassportTokens {
    key: DecodingKey,
    validation: Validation,
}

/// Fails while `PASSPORT_PUBLIC_KEY` is unset, so the guard never runs without a key.
#[singleton]
async fn passport_tokens(config: Section<PassportConfig>) -> laravel::Result<PassportTokens> {
    let pem = config
        .public_key
        .as_deref()
        .ok_or_else(|| laravel::Error::msg("PASSPORT_PUBLIC_KEY is not set"))?;

    Ok(PassportTokens::from_public_key(pem)?)
}

impl RequestGuard for PassportTokens {
    type User = User;

    async fn user(&self, request: &Request) -> laravel::Result<Option<User>> {
        let Some(bearer) = request.bearer_token() else {
            return Ok(None);
        };

        Ok(self.authenticate(bearer).await?.ok().map(|(user, _)| user))
    }
}

#[derive(Deserialize)]
struct Claims {
    aud: Audience,
    jti: String,
    sub: String,
    iat: Option<f64>,
    nbf: Option<f64>,
    exp: Option<f64>,
    #[serde(default)]
    scopes: Vec<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Audience {
    One(String),
    Many(Vec<String>),
}

impl PassportTokens {
    /// Read the public half of Passport's key pair, the contents of `oauth-public.key`.
    pub fn from_public_key(pem: &str) -> Result<Self, InvalidPublicKey> {
        let key = DecodingKey::from_rsa_pem(pem.as_bytes()).map_err(InvalidPublicKey)?;

        // Passport's dates carry microseconds, which jsonwebtoken cannot parse, so `verify` checks them.
        let mut validation = Validation::new(Algorithm::RS256);
        validation.validate_exp = false;
        validation.validate_nbf = false;
        validation.validate_aud = false;
        validation.required_spec_claims.clear();

        Ok(Self { key, validation })
    }

    /// Passport's `authenticateViaBearerToken`, checked against the current time.
    pub async fn authenticate(&self, bearer: &str) -> laravel::Result<Result<(User, AccessToken), Rejection>> {
        let token = match self.verify(bearer, laravel::now().timestamp()) {
            Ok(token) => token,
            Err(rejection) => return Ok(Err(rejection)),
        };

        Ok(token.user().await?.map(|user| (user, token)))
    }

    /// The checks league/oauth2-server makes before it looks at the database: RS256 signature,
    /// then `iat <= now`, `nbf <= now` and `now < exp`, each only when the claim is present.
    pub fn verify(&self, token: &str, now: Timestamp) -> Result<AccessToken, Rejection> {
        let claims = jsonwebtoken::decode::<Claims>(token, &self.key, &self.validation)
            .map_err(|error| match error.kind() {
                ErrorKind::InvalidSignature | ErrorKind::InvalidAlgorithm => Rejection::InvalidSignature,
                _ => Rejection::Malformed,
            })?
            .claims;

        let now = now.as_microsecond();
        if [claims.iat, claims.nbf]
            .into_iter()
            .flatten()
            .any(|at| microseconds(at) > now)
        {
            return Err(Rejection::NotYetValid);
        }
        if claims.exp.is_some_and(|exp| now >= microseconds(exp)) {
            return Err(Rejection::Expired);
        }

        let client_id = match claims.aud {
            Audience::One(client_id) => client_id,
            Audience::Many(audiences) => audiences.into_iter().next().ok_or(Rejection::Malformed)?,
        };

        Ok(AccessToken {
            id: claims.jti,
            client_id,
            user_id: claims.sub,
            scopes: claims.scopes,
        })
    }
}

impl AccessToken {
    /// Passport's `tokenCan`, without inherited scopes, which this app does not enable.
    pub fn can(&self, scope: &str) -> bool {
        self.scopes.iter().any(|granted| granted == "*" || granted == scope)
    }

    /// The database half of `authenticateViaBearerToken`, in its order: the stored token, its
    /// client, the subject, and the user the subject names.
    pub async fn user(&self) -> laravel::Result<Result<User, Rejection>> {
        let stored = PassportToken::query()
            .filter(PassportToken::id.eq(&self.id) & PassportToken::revoked.eq(false))
            .exists()
            .await?;
        if !stored {
            return Ok(Err(Rejection::Revoked));
        }

        let Some(client) = self.active_client().await? else {
            return Ok(Err(Rejection::InactiveClient));
        };

        if php::truthy(Some(&self.user_id)).is_none() {
            return Ok(Err(Rejection::MissingSubject));
        }
        if self.user_id == self.client_id && client.has_grant_type("client_credentials") {
            return Ok(Err(Rejection::ClientSubject));
        }

        // PHP's provider swallows the query error a non-numeric id raises, so it finds no one.
        let user = match self.user_id.parse::<i64>() {
            Ok(id) => User::find(id).await?,
            Err(_) => None,
        };

        Ok(user.ok_or(Rejection::UnknownUser))
    }

    /// Passport's `findActive` plus the guard's provider check. An audience that is not a UUID
    /// makes PHP's lookup throw; here it finds no client.
    async fn active_client(&self) -> laravel::Result<Option<PassportClient>> {
        let Ok(id) = Uuid::parse_str(&self.client_id) else {
            return Ok(None);
        };

        Ok(PassportClient::find(id).await?.filter(|client| {
            !client.revoked && php::truthy(client.provider.as_deref()).is_none_or(|provider| provider == USER_PROVIDER)
        }))
    }
}

/// lcobucci/jwt reads a numeric date claim as `U.u`, i.e. rounded to whole microseconds.
fn microseconds(seconds: f64) -> i64 {
    (seconds * 1_000_000.0).round() as i64
}
