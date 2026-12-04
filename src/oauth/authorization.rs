//! The authorization code flow's browser half: league's `validateAuthorizationRequest` and
//! `completeAuthorizationRequest`, and Passport's check for scopes the user granted before.

use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::tokens::{AuthCodePayload, active_client, basic_user, pkce_shaped, split_scopes, supports_grant};
use super::{
    AUTH_CODE_TTL, OAuthError, encrypt, has_scope, parameter, redirect_uri_with, unique_identifier, whole_seconds,
};
use crate::models::{PassportAuthCode, PassportClient, PassportToken};

/// A validated authorization request, kept in the session between the consent page and the
/// user's answer (Passport serializes league's `AuthorizationRequest` there).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthorizationRequest {
    pub client_id: String,
    /// The `redirect_uri` the request named, if any.
    pub redirect_uri: Option<String>,
    /// The client's only redirect URI, used when the request named none.
    pub client_redirect_uri: Option<String>,
    pub state: Option<String>,
    pub scopes: Vec<String>,
    pub code_challenge: Option<String>,
    pub code_challenge_method: Option<String>,
    pub user_id: Option<i64>,
}

impl AuthorizationRequest {
    /// `$authRequest->getRedirectUri() ?? $this->getClientRedirectUri($client)`.
    pub fn final_redirect_uri(&self) -> String {
        self.redirect_uri
            .clone()
            .or_else(|| self.client_redirect_uri.clone())
            .unwrap_or_default()
    }
}

/// `AuthCodeGrant::validateAuthorizationRequest` over the query string.
pub async fn validate(
    query: &Map<String, Value>,
    authorization: Option<&str>,
) -> laravel::Result<Result<(AuthorizationRequest, PassportClient), OAuthError>> {
    macro_rules! param {
        ($name:expr, $default:expr) => {
            match parameter(query, $name, $default) {
                Ok(value) => value,
                Err(error) => return Ok(Err(error)),
            }
        };
    }

    // `AuthCodeGrant::canRespondToAuthorizationRequest`, the only grant that answers here.
    if query.get("response_type").and_then(Value::as_str) != Some("code")
        || query.get("client_id").is_none_or(Value::is_null)
    {
        return Ok(Err(OAuthError::unsupported_grant_type()));
    }
    let Some(client_id) = param!("client_id", basic_user(authorization).as_deref()) else {
        return Ok(Err(OAuthError::invalid_request("client_id", None)));
    };
    let Some(client) = active_client(&client_id).await? else {
        return Ok(Err(OAuthError::invalid_client(authorization)));
    };
    if !supports_grant(&client, "authorization_code") {
        return Ok(Err(OAuthError::unauthorized_client()));
    }

    let allowed = client.redirect_uri_list();
    let redirect_uri = param!("redirect_uri", None);
    match &redirect_uri {
        Some(uri) if !redirect_uri_allowed(uri, &allowed) => {
            return Ok(Err(OAuthError::invalid_client(authorization)));
        }
        None if allowed.len() != 1 => return Ok(Err(OAuthError::invalid_client(authorization))),
        _ => {}
    }

    let state = param!("state", None);
    let scopes = split_scopes(param!("scope", Some("")).as_deref());
    if let Some(unknown) = scopes.iter().find(|scope| !has_scope(scope)) {
        let base = redirect_uri
            .clone()
            .or_else(|| allowed.first().cloned())
            .unwrap_or_default();
        let back = redirect_uri_with(&base, &[("state", state.clone())]);
        return Ok(Err(OAuthError::invalid_scope(unknown, Some(back))));
    }

    let (code_challenge, code_challenge_method) = match param!("code_challenge", None) {
        Some(challenge) => {
            let method = param!("code_challenge_method", Some("plain")).unwrap_or_default();
            if !matches!(method.as_str(), "plain" | "S256") {
                return Ok(Err(OAuthError::invalid_request(
                    "code_challenge_method",
                    Some("Code challenge method must be one of `plain`, `S256`"),
                )));
            }
            if !pkce_shaped(&challenge) {
                return Ok(Err(OAuthError::invalid_request(
                    "code_challenge",
                    Some("Code challenge must follow the specifications of RFC-7636."),
                )));
            }
            (Some(challenge), Some(method))
        }
        None if !client.is_confidential() => {
            return Ok(Err(OAuthError::invalid_request(
                "code_challenge",
                Some("Code challenge must be provided for public clients"),
            )));
        }
        None => (None, None),
    };

    Ok(Ok((
        AuthorizationRequest {
            client_id: client.id.to_string(),
            redirect_uri,
            client_redirect_uri: allowed.first().cloned(),
            state,
            scopes,
            code_challenge,
            code_challenge_method,
            user_id: None,
        },
        client,
    )))
}

/// league's `RedirectUriValidator`: an exact match, except that a loopback URI (`http` on
/// `127.0.0.1` or `[::1]`) may use any port.
fn redirect_uri_allowed(uri: &str, allowed: &[String]) -> bool {
    if is_loopback(uri) {
        let requested = without_port(uri);
        return allowed.iter().any(|candidate| without_port(candidate) == requested);
    }

    allowed.iter().any(|candidate| candidate == uri)
}

fn is_loopback(uri: &str) -> bool {
    let Some(rest) = uri.strip_prefix("http://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
    let host = match host.strip_prefix('[') {
        Some(_) => host.split_once(']').map_or(host, |(inner, _)| &host[..inner.len() + 1]),
        None => host.split(':').next().unwrap_or_default(),
    };

    matches!(host, "127.0.0.1" | "[::1]")
}

/// `(string) Uri::new($url)->withPort(null)`.
fn without_port(uri: &str) -> String {
    let Some((scheme, rest)) = uri.split_once("://") else {
        return uri.to_owned();
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    let host_end = match authority.rfind(']') {
        Some(bracket) => bracket + 1,
        None => authority.len(),
    };
    let host = match authority[..host_end].contains(']') {
        true => &authority[..host_end],
        false => authority.rsplit_once(':').map_or(authority, |(host, port)| {
            if port.bytes().all(|byte| byte.is_ascii_digit()) {
                host
            } else {
                authority
            }
        }),
    };

    format!("{scheme}://{host}{tail}")
}

/// Passport's `hasGrantedScopes`: an active token of the user for the client holds every
/// requested scope, or any active token at all when none is requested.
pub async fn has_granted_scopes(user_id: i64, client: &PassportClient, scopes: &[&str]) -> laravel::Result<bool> {
    let tokens = PassportToken::query()
        .filter(
            PassportToken::client_id.eq(client.id)
                & PassportToken::user_id.eq(user_id)
                & PassportToken::revoked.eq(false)
                & PassportToken::expires_at.gt(laravel::now().timestamp()),
        )
        .get()
        .await?;
    if scopes.is_empty() {
        return Ok(!tokens.is_empty());
    }
    let granted: Vec<String> = tokens
        .iter()
        .filter_map(|token| token.scopes.as_deref())
        .filter_map(|scopes| serde_json::from_str::<Value>(scopes).ok())
        .flat_map(flatten_strings)
        .collect();

    Ok(scopes.iter().all(|scope| granted.iter().any(|held| held == scope)))
}

/// `Arr::flatten` of a decoded `scopes` column, as the strings `diff` compares.
fn flatten_strings(value: Value) -> Vec<String> {
    match value {
        Value::Array(items) => items.into_iter().flat_map(flatten_strings).collect(),
        Value::Object(map) => map.into_iter().flat_map(|(_, value)| flatten_strings(value)).collect(),
        Value::String(text) => vec![text],
        Value::Number(number) => vec![number.to_string()],
        Value::Bool(true) => vec!["1".to_owned()],
        _ => vec![String::new()],
    }
}

/// `completeAuthorizationRequest`: approved, a redirect back with a new code; denied, the
/// `access_denied` redirect.
pub async fn complete(request: &AuthorizationRequest, approved: bool) -> laravel::Result<Response> {
    let final_uri = request.final_redirect_uri();
    if !approved {
        let back = redirect_uri_with(&final_uri, &[("state", request.state.clone())]);
        return Ok(OAuthError::access_denied("The user denied the request", back).into_response(false));
    }

    let user_id = request.user_id.ok_or_else(|| {
        laravel::Error::msg("An instance of UserEntityInterface should be set on the AuthorizationRequest")
    })?;
    let client_id = laravel::str::Uuid::parse_str(&request.client_id).map_err(laravel::Error::from)?;
    let expires_at = laravel::now().timestamp() + AUTH_CODE_TTL;
    let code = PassportAuthCode::create()
        .id(unique_identifier())
        .user_id(user_id)
        .client_id(client_id)
        .scopes(Some(crate::php::json::encode_escaped(&serde_json::json!(
            request.scopes
        ))))
        .revoked(false)
        .expires_at(Some(whole_seconds(expires_at)))
        .await?;
    let payload = AuthCodePayload {
        client_id: request.client_id.clone(),
        redirect_uri: request.redirect_uri.clone(),
        auth_code_id: code.id,
        scopes: request.scopes.clone(),
        user_id: user_id.to_string(),
        expire_time: expires_at.as_second(),
        code_challenge: request.code_challenge.clone(),
        code_challenge_method: request.code_challenge_method.clone(),
    };
    let code = encrypt(serde_json::to_string(&payload).map_err(laravel::Error::from)?).await?;
    let location = redirect_uri_with(&final_uri, &[("code", Some(code)), ("state", request.state.clone())]);

    Ok(Response::new(String::new())
        .with_status(302)
        .with_header("location", location))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loopback_redirect_may_change_its_port() {
        let allowed = vec![
            "http://127.0.0.1:3000/callback".to_owned(),
            "https://claude.ai/cb".to_owned(),
        ];
        assert!(redirect_uri_allowed("http://127.0.0.1:49152/callback", &allowed));
        assert!(redirect_uri_allowed("https://claude.ai/cb", &allowed));
        assert!(!redirect_uri_allowed("https://claude.ai:444/cb", &allowed));
        assert!(!redirect_uri_allowed("http://localhost:49152/callback", &allowed));
    }

    #[test]
    fn ports_are_dropped_from_the_authority_only() {
        assert_eq!(without_port("http://[::1]:8080/a?b=1"), "http://[::1]/a?b=1");
        assert_eq!(without_port("http://127.0.0.1/a"), "http://127.0.0.1/a");
    }
}
