//! `POST /oauth/token`: league's `AuthorizationServer::respondToAccessTokenRequest` with the grants
//! Passport enables, and the bearer response with its encrypted refresh token.

use base64::Engine;
use jsonwebtoken::{Algorithm, Header};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::{
    ACCESS_TOKEN_TTL, OAuthError, REFRESH_TOKEN_TTL, TokenSigner, decrypt, encrypt, has_scope, parameter,
    unique_identifier, whole_seconds,
};
use crate::models::{PassportAuthCode, PassportClient, PassportRefreshToken, PassportToken};
use crate::php;

use super::device::DEVICE_CODE_GRANT;

/// The token request: its body (league reads only the parsed body) and its `Authorization` header.
pub struct TokenRequest<'a> {
    pub body: &'a Map<String, Value>,
    pub authorization: Option<&'a str>,
}

/// The JSON a token request ends with: `200` with the tokens, or an OAuth error.
pub async fn respond(request: &TokenRequest<'_>) -> laravel::Result<Response> {
    let grant_type = request.body.get("grant_type").and_then(Value::as_str);
    let outcome = match grant_type {
        Some("authorization_code") => authorization_code(request).await?,
        Some("refresh_token") => refresh_token(request).await?,
        Some("client_credentials") => client_credentials(request).await?,
        Some(DEVICE_CODE_GRANT) => device_code(request).await?,
        _ => Err(OAuthError::unsupported_grant_type()),
    };

    Ok(match outcome {
        Ok(issued) => issued.into_response(),
        Err(error) => error.into_response(false),
    })
}

/// An access token, and the refresh token issued with it.
pub struct Issued {
    token: PassportToken,
    jwt: String,
    refresh_token: Option<String>,
}

impl Issued {
    /// `BearerTokenResponse::generateHttpResponse`.
    fn into_response(self) -> Response {
        let expires_at = self.token.expires_at.map_or(0, |at| at.as_second());
        let mut body = Map::new();
        body.insert("token_type".to_owned(), json!("Bearer"));
        body.insert(
            "expires_in".to_owned(),
            json!(expires_at - laravel::now().timestamp().as_second()),
        );
        body.insert("access_token".to_owned(), json!(self.jwt));
        if let Some(refresh_token) = self.refresh_token {
            body.insert("refresh_token".to_owned(), json!(refresh_token));
        }

        Response::new(crate::php::json::encode_escaped(&Value::Object(body)))
            .with_header("pragma", "no-cache")
            .with_header("cache-control", "no-store, private")
            .with_header("content-type", "application/json; charset=UTF-8")
    }
}

/// The payload of an encrypted refresh token, as league writes it.
#[derive(Serialize, Deserialize)]
struct RefreshPayload {
    client_id: String,
    refresh_token_id: String,
    access_token_id: String,
    scopes: Vec<String>,
    user_id: Option<String>,
    expire_time: i64,
}

/// The payload of an encrypted authorization code (`completeAuthorizationRequest`).
#[derive(Serialize, Deserialize)]
pub struct AuthCodePayload {
    pub client_id: String,
    pub redirect_uri: Option<String>,
    pub auth_code_id: String,
    pub scopes: Vec<String>,
    pub user_id: String,
    pub expire_time: i64,
    pub code_challenge: Option<String>,
    pub code_challenge_method: Option<String>,
}

pub(super) type Grant = Result<Issued, OAuthError>;

/// `AuthCodeGrant::respondToAccessTokenRequest`.
async fn authorization_code(request: &TokenRequest<'_>) -> laravel::Result<Grant> {
    let client = match validate_client(request, "authorization_code").await? {
        Ok(client) => client,
        Err(error) => return Ok(Err(error)),
    };
    let encrypted = match parameter(request.body, "code", None) {
        Ok(Some(code)) => code,
        Ok(None) => return Ok(Err(OAuthError::invalid_request("code", None))),
        Err(error) => return Ok(Err(error)),
    };
    let invalid_code = || OAuthError::invalid_grant("Cannot validate the provided authorization code");
    let Some(plaintext) = decrypt(encrypted).await? else {
        return Ok(Err(invalid_code()));
    };
    let decoded: Value = serde_json::from_str(&plaintext).unwrap_or(Value::Null);
    if decoded.get("auth_code_id").is_none() {
        return Ok(Err(OAuthError::invalid_request(
            "code",
            Some("Authorization code malformed"),
        )));
    }
    let payload: AuthCodePayload = serde_json::from_value(decoded).map_err(laravel::Error::from)?;

    if laravel::now().timestamp().as_second() > payload.expire_time {
        return Ok(Err(OAuthError::invalid_grant("Authorization code has expired")));
    }
    let live = PassportAuthCode::query()
        .filter(PassportAuthCode::id.eq(&payload.auth_code_id) & PassportAuthCode::revoked.eq(false))
        .exists()
        .await?;
    if !live {
        return Ok(Err(OAuthError::invalid_grant("Authorization code has been revoked")));
    }
    if payload.client_id != client.id.to_string() {
        return Ok(Err(OAuthError::invalid_request(
            "code",
            Some("Authorization code was not issued to this client"),
        )));
    }
    let redirect_uri = match parameter(request.body, "redirect_uri", None) {
        Ok(uri) => uri,
        Err(error) => return Ok(Err(error)),
    };
    if payload.redirect_uri.is_some() && redirect_uri.is_none() {
        return Ok(Err(OAuthError::invalid_request("redirect_uri", None)));
    }
    if redirect_uri.is_some() && payload.redirect_uri != redirect_uri {
        return Ok(Err(OAuthError::invalid_request(
            "redirect_uri",
            Some("Invalid redirect URI"),
        )));
    }
    // `validateScopes` on the payload: a scope unknown by now fails the code like a bad decrypt.
    if !payload.scopes.iter().all(|scope| has_scope(scope)) {
        return Ok(Err(invalid_code()));
    }
    let scopes = finalize_scopes(&payload.scopes, "authorization_code");

    let verifier = match parameter(request.body, "code_verifier", None) {
        Ok(verifier) => verifier,
        Err(error) => return Ok(Err(error)),
    };
    if payload.code_challenge.is_none() && verifier.is_some() {
        return Ok(Err(OAuthError::invalid_request(
            "code_challenge",
            Some("code_verifier received when no code_challenge is present"),
        )));
    }
    if let Some(challenge) = &payload.code_challenge
        && let Err(error) = verify_code_challenge(challenge, payload.code_challenge_method.as_deref(), verifier)
    {
        return Ok(Err(error));
    }

    let issued = issue(&client, Some(&payload.user_id), &scopes).await?;
    PassportAuthCode::query()
        .filter(PassportAuthCode::id.eq(&payload.auth_code_id))
        .update()
        .revoked(true)
        .await?;

    Ok(Ok(issued))
}

/// `validateCodeChallenge` with Passport's two verifiers, `plain` and `S256`.
fn verify_code_challenge(challenge: &str, method: Option<&str>, verifier: Option<String>) -> Result<(), OAuthError> {
    let Some(verifier) = verifier else {
        return Err(OAuthError::invalid_request("code_verifier", None));
    };
    if !pkce_shaped(&verifier) {
        return Err(OAuthError::invalid_request(
            "code_verifier",
            Some("Code Verifier must follow the specifications of RFC-7636."),
        ));
    }
    let matches = match method {
        None => return Ok(()),
        Some("plain") => subtle_equal(verifier.as_bytes(), challenge.as_bytes()),
        Some("S256") => {
            use sha2::Digest;
            let digest = sha2::Sha256::digest(verifier.as_bytes());
            let encoded = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest);
            subtle_equal(encoded.as_bytes(), challenge.as_bytes())
        }
        Some(other) => {
            return Err(OAuthError::server_error(&format!(
                "Unsupported code challenge method `{other}`"
            )));
        }
    };

    if matches {
        Ok(())
    } else {
        Err(OAuthError::invalid_grant("Failed to verify `code_verifier`."))
    }
}

fn subtle_equal(left: &[u8], right: &[u8]) -> bool {
    use subtle::ConstantTimeEq;
    left.ct_eq(right).into()
}

/// RFC 7636's shape for a code challenge and a code verifier: 43 to 128 unreserved characters.
pub fn pkce_shaped(value: &str) -> bool {
    (43..=128).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~'))
}

/// `RefreshTokenGrant::respondToAccessTokenRequest`.
async fn refresh_token(request: &TokenRequest<'_>) -> laravel::Result<Grant> {
    let client = match validate_client(request, "refresh_token").await? {
        Ok(client) => client,
        Err(error) => return Ok(Err(error)),
    };
    let encrypted = match parameter(request.body, "refresh_token", None) {
        Ok(Some(token)) => token,
        Ok(None) => return Ok(Err(OAuthError::invalid_request("refresh_token", None))),
        Err(error) => return Ok(Err(error)),
    };
    let Some(plaintext) = decrypt(encrypted).await? else {
        return Ok(Err(OAuthError::invalid_refresh_token(
            "Cannot decrypt the refresh token",
        )));
    };
    let old: RefreshPayload = serde_json::from_str(&plaintext).map_err(laravel::Error::from)?;
    if old.client_id != client.id.to_string() {
        return Ok(Err(OAuthError::invalid_refresh_token("Token is not linked to client")));
    }
    if old.expire_time < laravel::now().timestamp().as_second() {
        return Ok(Err(OAuthError::invalid_refresh_token("Token has expired")));
    }
    let live = PassportRefreshToken::query()
        .filter(PassportRefreshToken::id.eq(&old.refresh_token_id) & PassportRefreshToken::revoked.eq(false))
        .exists()
        .await?;
    if !live {
        return Ok(Err(OAuthError::invalid_refresh_token("Token has been revoked")));
    }

    let requested = match parameter(request.body, "scope", Some(&old.scopes.join(" "))) {
        Ok(scope) => split_scopes(scope.as_deref()),
        Err(error) => return Ok(Err(error)),
    };
    if let Some(unknown) = requested.iter().find(|scope| !has_scope(scope)) {
        return Ok(Err(OAuthError::invalid_scope(unknown, None)));
    }
    if let Some(widened) = requested.iter().find(|scope| !old.scopes.contains(scope)) {
        return Ok(Err(OAuthError::invalid_scope(widened, None)));
    }
    let scopes = finalize_scopes(&requested, "refresh_token");

    PassportToken::query()
        .filter(PassportToken::id.eq(&old.access_token_id))
        .update()
        .revoked(true)
        .await?;
    PassportRefreshToken::query()
        .filter(PassportRefreshToken::id.eq(&old.refresh_token_id))
        .update()
        .revoked(true)
        .await?;

    Ok(Ok(issue(&client, old.user_id.as_deref(), &scopes).await?))
}

/// `ClientCredentialsGrant::respondToAccessTokenRequest`: confidential clients only, no user and no
/// refresh token.
async fn client_credentials(request: &TokenRequest<'_>) -> laravel::Result<Grant> {
    let client = match validate_client(request, "client_credentials").await? {
        Ok(client) => client,
        Err(error) => return Ok(Err(error)),
    };
    if !client.is_confidential() {
        return Ok(Err(OAuthError::invalid_client(request.authorization)));
    }
    let requested = match parameter(request.body, "scope", None) {
        Ok(scope) => split_scopes(scope.as_deref()),
        Err(error) => return Ok(Err(error)),
    };
    if let Some(unknown) = requested.iter().find(|scope| !has_scope(scope)) {
        return Ok(Err(OAuthError::invalid_scope(unknown, None)));
    }
    let scopes = finalize_scopes(&requested, "client_credentials");

    Ok(Ok(issue_without_refresh(&client, None, &scopes).await?))
}

/// `DeviceCodeGrant::respondToAccessTokenRequest`.
async fn device_code(request: &TokenRequest<'_>) -> laravel::Result<Grant> {
    let client = match validate_client(request, DEVICE_CODE_GRANT).await? {
        Ok(client) => client,
        Err(error) => return Ok(Err(error)),
    };
    let code = match parameter(request.body, "device_code", None) {
        Ok(Some(code)) => code,
        Ok(None) => return Ok(Err(OAuthError::invalid_request("device_code", None))),
        Err(error) => return Ok(Err(error)),
    };

    super::device::poll(&client, &code).await
}

/// `AbstractGrant::validateClient`: the client from the body or Basic auth, active, allowed the
/// grant, and with its secret when it is confidential.
pub(super) async fn validate_client(
    request: &TokenRequest<'_>,
    grant: &str,
) -> laravel::Result<Result<PassportClient, OAuthError>> {
    let (basic_user, basic_password) = basic_credentials(request.authorization);
    let client_id = match parameter(request.body, "client_id", basic_user.as_deref()) {
        Ok(Some(client_id)) => client_id,
        Ok(None) => return Ok(Err(OAuthError::invalid_request("client_id", None))),
        Err(error) => return Ok(Err(error)),
    };
    let secret = match parameter(request.body, "client_secret", basic_password.as_deref()) {
        Ok(secret) => secret.unwrap_or_default(),
        Err(error) => return Ok(Err(error)),
    };

    let client = match active_client(&client_id).await? {
        Some(client) => client,
        None => return Ok(Err(OAuthError::invalid_client(request.authorization))),
    };
    if !supports_grant(&client, grant) {
        return Ok(Err(OAuthError::unauthorized_client()));
    }
    if client.is_confidential() {
        if secret.is_empty() {
            return Ok(Err(OAuthError::invalid_request("client_secret", None)));
        }
        if !laravel::hash::check(&secret, client.secret.as_deref().unwrap_or_default()).await {
            return Ok(Err(OAuthError::invalid_client(request.authorization)));
        }
    }

    Ok(Ok(client))
}

/// `ClientRepository::findActive`. Postgres refuses an id that is no `uuid`, and the PHP app's
/// lookup throws on it, so such an id is a server error here too.
pub async fn active_client(id: &str) -> laravel::Result<Option<PassportClient>> {
    let uuid = Uuid::parse_str(id)
        .ok()
        .filter(|_| postgres_uuid_syntax(id))
        .ok_or_else(|| laravel::Error::msg(format!("invalid input syntax for type uuid: \"{id}\"")))?;

    Ok(PassportClient::find(uuid).await?.filter(|client| !client.revoked))
}

/// The text forms Postgres reads as a `uuid` and `Uuid::parse_str` reads alike: 32 hex digits,
/// with or without the four hyphens, optionally in braces.
fn postgres_uuid_syntax(id: &str) -> bool {
    let inner = id
        .strip_prefix('{')
        .and_then(|rest| rest.strip_suffix('}'))
        .unwrap_or(id);
    let digits: String = inner.chars().filter(|character| *character != '-').collect();

    digits.len() == 32 && digits.chars().all(|digit| digit.is_ascii_hexdigit()) && !inner.starts_with('-')
}

/// The Bridge client's `supportsGrantType`: the decoded `grant_types` list holds the grant.
pub fn supports_grant(client: &PassportClient, grant: &str) -> bool {
    serde_json::from_str::<Vec<String>>(&client.grant_types)
        .is_ok_and(|grants| grants.iter().any(|granted| granted == grant))
}

/// `PHP_AUTH_USER`, the user of a Basic `Authorization` header.
pub fn basic_user(authorization: Option<&str>) -> Option<String> {
    basic_credentials(authorization).0
}

/// `getBasicAuthCredentials`.
fn basic_credentials(authorization: Option<&str>) -> (Option<String>, Option<String>) {
    let Some(header) = authorization else {
        return (None, None);
    };
    if header.len() < 6 || !header[..6].eq_ignore_ascii_case("basic ") {
        return (None, None);
    }
    // `base64_decode($value, true)`: the alphabet only, padding optional.
    let engine = base64::engine::GeneralPurpose::new(
        &base64::alphabet::STANDARD,
        base64::engine::GeneralPurposeConfig::new()
            .with_decode_padding_mode(base64::engine::DecodePaddingMode::Indifferent),
    );
    let Ok(decoded) = engine.decode(&header[6..]) else {
        return (None, None);
    };
    let decoded = String::from_utf8_lossy(&decoded).into_owned();
    match decoded.split_once(':') {
        Some(("", _)) => (None, None),
        Some((user, password)) => (Some(user.to_owned()), Some(password.to_owned())),
        None => (None, None),
    }
}

/// `convertScopesQueryStringToArray`.
pub fn split_scopes(scope: Option<&str>) -> Vec<String> {
    scope
        .map(|scope| {
            php::trim(scope)
                .split(' ')
                .filter(|scope| !scope.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// Passport's `ScopeRepository::finalizeScopes`: `*` only for the grants that may hold it, and
/// only known scopes (the clients have no `scopes` column, so every client holds every scope).
fn finalize_scopes(scopes: &[String], grant: &str) -> Vec<String> {
    let keeps_wildcard = matches!(grant, "password" | "personal_access" | "client_credentials");

    scopes
        .iter()
        .filter(|scope| keeps_wildcard || scope.as_str() != "*")
        .filter(|scope| has_scope(scope))
        .cloned()
        .collect()
}

/// `issueAccessToken` then `issueRefreshToken`, for a client allowed the refresh grant.
pub(super) async fn issue(
    client: &PassportClient,
    user_id: Option<&str>,
    scopes: &[String],
) -> laravel::Result<Issued> {
    let mut issued = issue_without_refresh(client, user_id, scopes).await?;
    if !supports_grant(client, "refresh_token") {
        return Ok(issued);
    }

    let expires_at = laravel::now().timestamp() + REFRESH_TOKEN_TTL;
    let refresh = PassportRefreshToken::create()
        .id(unique_identifier())
        .access_token_id(issued.token.id.clone())
        .revoked(false)
        .expires_at(Some(whole_seconds(expires_at)))
        .await?;
    let payload = RefreshPayload {
        client_id: client.id.to_string(),
        refresh_token_id: refresh.id.clone(),
        access_token_id: issued.token.id.clone(),
        scopes: scopes.to_vec(),
        user_id: user_id.map(str::to_owned),
        expire_time: expires_at.as_second(),
    };
    issued.refresh_token = Some(encrypt(serde_json::to_string(&payload).map_err(laravel::Error::from)?).await?);

    Ok(issued)
}

async fn issue_without_refresh(
    client: &PassportClient,
    user_id: Option<&str>,
    scopes: &[String],
) -> laravel::Result<Issued> {
    let issued_at = laravel::now().timestamp();
    let expires_at = issued_at + ACCESS_TOKEN_TTL;
    let user = match user_id {
        Some(id) => Some(id.parse::<i64>().map_err(laravel::Error::from)?),
        None => None,
    };
    let token = PassportToken::create()
        .id(unique_identifier())
        .user_id(user)
        .client_id(client.id)
        .scopes(Some(crate::php::json::encode_escaped(&json!(scopes))))
        .revoked(false)
        .expires_at(Some(whole_seconds(expires_at)))
        .await?;
    let subject = user_id.map_or_else(|| client.id.to_string(), str::to_owned);
    let jwt = sign(
        &client.id.to_string(),
        &token.id,
        issued_at,
        expires_at,
        &subject,
        scopes,
    )
    .await?;

    Ok(Issued {
        token,
        jwt,
        refresh_token: None,
    })
}

/// The claims of league's `convertToJWT`, in its order.
#[derive(Serialize)]
struct Claims<'a> {
    aud: &'a str,
    jti: &'a str,
    iat: Value,
    nbf: Value,
    exp: Value,
    sub: &'a str,
    scopes: &'a [String],
}

async fn sign(
    client_id: &str,
    token_id: &str,
    issued_at: Timestamp,
    expires_at: Timestamp,
    subject: &str,
    scopes: &[String],
) -> laravel::Result<String> {
    let signer = laravel::resolve::<TokenSigner>().await?;
    let claims = Claims {
        aud: client_id,
        jti: token_id,
        iat: date_claim(issued_at),
        nbf: date_claim(issued_at),
        exp: date_claim(expires_at),
        sub: subject,
        scopes,
    };

    jsonwebtoken::encode(&Header::new(Algorithm::RS256), &claims, &signer.key).map_err(laravel::Error::from)
}

/// lcobucci/jwt's date claim: whole seconds as an integer, else `U.u` as a float.
fn date_claim(moment: Timestamp) -> Value {
    let micros = moment.subsec_microsecond();
    if micros == 0 {
        return json!(moment.as_second());
    }

    format!("{}.{micros:06}", moment.as_second())
        .parse::<f64>()
        .map_or_else(|_| json!(moment.as_second()), |seconds| json!(seconds))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scopes_split_like_league() {
        assert_eq!(split_scopes(Some(" mcp:use  * ")), vec!["mcp:use", "*"]);
        assert!(split_scopes(None).is_empty());
    }

    #[test]
    fn the_wildcard_scope_is_dropped_from_user_grants() {
        let scopes = vec!["*".to_owned(), "mcp:use".to_owned()];
        assert_eq!(finalize_scopes(&scopes, "authorization_code"), vec!["mcp:use"]);
        assert_eq!(finalize_scopes(&scopes, "client_credentials"), scopes);
    }

    #[test]
    fn pkce_values_follow_rfc_7636() {
        assert!(pkce_shaped(&"a".repeat(43)));
        assert!(!pkce_shaped(&"a".repeat(42)));
        assert!(!pkce_shaped(&format!("{}+", "a".repeat(43))));
    }

    #[test]
    fn an_s256_challenge_is_checked_against_the_verifier() {
        // RFC 7636, appendix B.
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk".to_owned();
        let challenge = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
        assert!(verify_code_challenge(challenge, Some("S256"), Some(verifier.clone())).is_ok());
        assert!(verify_code_challenge("x", Some("S256"), Some(verifier)).is_err());
    }

    #[test]
    fn date_claims_carry_microseconds_only_when_present() {
        assert_eq!(
            date_claim(Timestamp::from_second(1_700_000_000).unwrap()),
            json!(1_700_000_000)
        );
        assert_eq!(
            date_claim(Timestamp::from_microsecond(1_700_000_000_123_450).unwrap()),
            json!(1_700_000_000.123_45)
        );
    }

    #[test]
    fn uuid_syntax_follows_postgres() {
        assert!(postgres_uuid_syntax("0192d3c4-5e6f-7a8b-9c0d-1e2f3a4b5c6d"));
        assert!(postgres_uuid_syntax("{0192d3c45e6f7a8b9c0d1e2f3a4b5c6d}"));
        assert!(!postgres_uuid_syntax("not-a-uuid"));
    }
}
