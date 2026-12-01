use jsonwebtoken::errors::ErrorKind;
use jsonwebtoken::{Algorithm, DecodingKey, Validation};
use laravel::db;
use laravel::time::Timestamp;
use serde::Deserialize;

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
}

/// A Passport access token whose signature, validity window and database record checked out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessToken {
    pub id: String,
    pub client_id: String,
    pub user_id: String,
    pub scopes: Vec<String>,
}

impl AccessToken {
    /// Passport's `tokenCan`, without inherited scopes, which this app does not enable.
    pub fn can(&self, scope: &str) -> bool {
        self.scopes.iter().any(|granted| granted == "*" || granted == scope)
    }
}

/// Validates the RS256 access tokens Laravel Passport issues, as its `api` guard does.
pub struct PassportTokens {
    key: DecodingKey,
    validation: Validation,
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

#[derive(db::FromRow)]
struct TokenRecord {
    revoked: bool,
    client_revoked: Option<bool>,
    client_provider: Option<String>,
}

impl PassportTokens {
    /// Read the public half of Passport's key pair (`oauth-public.key`, or `PASSPORT_PUBLIC_KEY`).
    pub fn from_public_key(pem: &str) -> Result<Self, InvalidPublicKey> {
        let key = DecodingKey::from_rsa_pem(pem.as_bytes()).map_err(InvalidPublicKey)?;

        // Passport's dates carry microseconds, which jsonwebtoken cannot parse, so `verify` checks them...
        let mut validation = Validation::new(Algorithm::RS256);
        validation.validate_exp = false;
        validation.validate_nbf = false;
        validation.validate_aud = false;
        validation.required_spec_claims.clear();

        Ok(Self { key, validation })
    }

    /// Authenticate a bearer token now: signature, validity window, stored record and client.
    pub async fn validate(&self, token: &str) -> laravel::Result<Result<AccessToken, Rejection>> {
        let token = match self.verify(token, laravel::now().timestamp()) {
            Ok(token) => token,
            Err(rejection) => return Ok(Err(rejection)),
        };

        let (id, client_id) = (&token.id, &token.client_id);
        let record = db::query!(
            "SELECT t.revoked, c.revoked AS client_revoked, c.provider AS client_provider
            FROM oauth_access_tokens t
            LEFT JOIN oauth_clients c ON c.id::text = lower({client_id})
            WHERE t.id = {id}"
        )
        .select_as::<TokenRecord>()
        .await?
        .into_iter()
        .next();

        Ok(match record {
            None | Some(TokenRecord { revoked: true, .. }) => Err(Rejection::Revoked),
            Some(record) if !record.is_client_active() => Err(Rejection::InactiveClient),
            Some(_) => Ok(token),
        })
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

impl TokenRecord {
    fn is_client_active(&self) -> bool {
        self.client_revoked == Some(false)
            && self
                .client_provider
                .as_deref()
                .is_none_or(|provider| provider.is_empty() || provider == USER_PROVIDER)
    }
}

/// lcobucci/jwt reads a numeric date claim as `U.u`, i.e. rounded to whole microseconds.
fn microseconds(seconds: f64) -> i64 {
    (seconds * 1_000_000.0).round() as i64
}
