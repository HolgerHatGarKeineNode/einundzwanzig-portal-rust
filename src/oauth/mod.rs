//! The OAuth 2.1 server MCP clients sign in through: the PHP app's Laravel Passport (v13) over
//! league/oauth2-server, with its tables, its encrypted authorization codes and refresh tokens, and
//! its RS256 access tokens, so codes, tokens and clients issued by either app work in the other.
//!
//! Only the grants the PHP app enables answer: `authorization_code` with PKCE, `refresh_token`,
//! `client_credentials` and the device code grant's token polling.

pub mod authorization;
pub mod crypt;
pub mod device;
mod error;
pub mod tokens;
pub mod transient;

use base64::Engine;
use jsonwebtoken::EncodingKey;
use laravel::config::Section;
use laravel::container::singleton;
use laravel::time::{SignedDuration, Timestamp};
use serde_json::{Map, Value};

pub use error::OAuthError;

use crate::config::services::PassportConfig;
use crate::php;

/// `Passport::tokensCan`, as laravel/mcp's `Registrar::ensureMcpScope` defines it.
pub const SCOPES: [(&str, &str); 1] = [("mcp:use", "Use MCP server")];

/// `Passport::tokensExpireIn(now()->addHours(8))`.
pub const ACCESS_TOKEN_TTL: SignedDuration = SignedDuration::from_hours(8);
/// `Passport::refreshTokensExpireIn(now()->addDays(14))`.
pub const REFRESH_TOKEN_TTL: SignedDuration = SignedDuration::from_hours(14 * 24);
/// `new DateInterval('PT10M')` of Passport's auth code grant.
pub const AUTH_CODE_TTL: SignedDuration = SignedDuration::from_mins(10);

/// The grant types of a client laravel/mcp registers.
pub const REGISTERED_GRANT_TYPES: [&str; 2] = ["authorization_code", "refresh_token"];

/// Where Passport keeps its private key by default (`Passport::keyPath`).
const PRIVATE_KEY_FILE: &str = "oauth-private.key";

/// `Passport::hasScope`.
pub fn has_scope(id: &str) -> bool {
    id == "*" || SCOPES.iter().any(|(scope, _)| *scope == id)
}

/// `Passport::scopesFor`: the known scopes among `ids`, with their descriptions.
pub fn scopes_for(ids: &[String]) -> Vec<(&'static str, &'static str)> {
    let mut unique: Vec<&String> = Vec::new();
    for id in ids {
        if !unique.contains(&id) {
            unique.push(id);
        }
    }

    unique
        .into_iter()
        .filter_map(|id| SCOPES.iter().find(|(scope, _)| scope == id).copied())
        .collect()
}

/// league's `parseParam`: a scalar parameter trimmed, an empty one as the default, anything
/// else an `invalid_request` for that parameter.
pub fn parameter(input: &Map<String, Value>, name: &str, default: Option<&str>) -> Result<Option<String>, OAuthError> {
    let value = match input.get(name) {
        None | Some(Value::Null) => String::new(),
        Some(Value::Array(_) | Value::Object(_)) => return Err(OAuthError::invalid_request(name, None)),
        Some(scalar) => php::trim(&php_string(scalar)).to_owned(),
    };
    if !value.is_empty() {
        return Ok(Some(value));
    }

    Ok(default
        .map(php::trim)
        .filter(|default| !default.is_empty())
        .map(str::to_owned))
}

/// `(string) $scalar` of a decoded JSON or form value.
fn php_string(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Bool(true) => "1".to_owned(),
        Value::Number(number) => number.to_string(),
        _ => String::new(),
    }
}

/// PHP's `http_build_query` of flat pairs: `null` values left out, keys and values
/// `urlencode`d.
pub fn build_query(pairs: &[(&str, Option<String>)]) -> String {
    pairs
        .iter()
        .filter_map(|(key, value)| {
            value
                .as_ref()
                .map(|value| format!("{}={}", php::urlencode(key), php::urlencode(value)))
        })
        .collect::<Vec<_>>()
        .join("&")
}

/// league's `makeRedirectUri`: the parameters appended after `?`, or after `&` when the URI
/// already has a query.
pub fn redirect_uri_with(uri: &str, pairs: &[(&str, Option<String>)]) -> String {
    let delimiter = if uri.contains('?') { '&' } else { '?' };

    format!("{uri}{delimiter}{}", build_query(pairs))
}

/// The password Passport encrypts codes and refresh tokens with: the raw bytes of `APP_KEY`
/// (`app('encrypter')->getKey()`), never logged.
pub fn encryption_password() -> laravel::Result<Vec<u8>> {
    let key = laravel::config().app.key.clone().unwrap_or_default();
    match key.strip_prefix("base64:") {
        Some(encoded) => base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .map_err(|_| laravel::Error::msg("APP_KEY is not valid base64")),
        None => Ok(key.as_bytes().to_vec()),
    }
}

/// `Crypto::encryptWithPassword` off the async runtime: PBKDF2 runs 100,000 rounds.
pub async fn encrypt(plaintext: String) -> laravel::Result<String> {
    let password = encryption_password()?;
    tokio::task::spawn_blocking(move || crypt::encrypt(&plaintext, &password))
        .await
        .map_err(laravel::Error::from)
}

/// `Crypto::decryptWithPassword`, `None` for a wrong key or a modified ciphertext.
pub async fn decrypt(ciphertext: String) -> laravel::Result<Option<String>> {
    let password = encryption_password()?;
    tokio::task::spawn_blocking(move || crypt::decrypt(&ciphertext, &password).ok())
        .await
        .map_err(laravel::Error::from)
}

/// league's `generateUniqueIdentifier()`: 40 random bytes as hex.
pub fn unique_identifier() -> String {
    let mut bytes = [0u8; 40];
    getrandom::fill(&mut bytes).expect("the operating system's random source is available");
    hex::encode(bytes)
}

/// A moment as Laravel stores it in a `timestamp(0)` column: the microseconds cut off, not
/// rounded as Postgres would round them.
pub fn whole_seconds(moment: Timestamp) -> Timestamp {
    Timestamp::from_second(moment.as_second()).unwrap_or(moment)
}

/// The private half of Passport's key pair, which signs every access token.
pub struct TokenSigner {
    pub(crate) key: EncodingKey,
}

/// Passport's `makeCryptKey('private')`: `PASSPORT_PRIVATE_KEY` with literal `\n` turned into line
/// breaks, or `storage/oauth-private.key` when the variable is empty. Without a valid key no
/// token is issued; the key is never printed.
#[singleton]
async fn token_signer(config: Section<PassportConfig>) -> laravel::Result<TokenSigner> {
    let pem = match config.private_key.as_deref().map(|key| key.replace("\\n", "\n")) {
        Some(pem) if php::truthy(Some(&pem)).is_some() => pem,
        _ => {
            let path = laravel::config().app.storage_path(PRIVATE_KEY_FILE);
            tokio::fs::read_to_string(&path).await.map_err(|error| {
                laravel::Error::msg(format!(
                    "PASSPORT_PRIVATE_KEY is not set and {} is not readable: {error}",
                    path.display()
                ))
            })?
        }
    };
    let key = EncodingKey::from_rsa_pem(pem.as_bytes())
        .map_err(|_| laravel::Error::msg("the Passport private key is not a valid RSA PEM key"))?;

    Ok(TokenSigner { key })
}
