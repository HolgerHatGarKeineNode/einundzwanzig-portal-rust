//! Passport's transient token: `POST /oauth/token/refresh` hands a signed-in browser a
//! `laravel_token` cookie (`ApiTokenCookieFactory`), and the `api` guard accepts that cookie on
//! `/mcp` when the request also carries the session's CSRF token
//! (`TokenGuard::authenticateViaCookie`). The token is an HS256 JWT keyed with the raw `APP_KEY`.

use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation};
use laravel::cookie::Cookie;
use laravel::prelude::*;
use serde_json::{Map, Value, json};
use subtle::ConstantTimeEq;

use crate::models::User;

/// `Passport::cookie()`.
pub const COOKIE: &str = "laravel_token";
/// The length of Laravel's `CookieValuePrefix` (a 40-character HMAC and `|`), which Passport cuts
/// off a decrypted cookie without checking it.
const COOKIE_PREFIX: usize = 41;

/// `ApiTokenCookieFactory::make`: valid for the session's lifetime, with the session cookie's
/// attributes. The `web` group encrypts it on the way out.
pub fn cookie(user_id: i64, csrf_token: &str, key: &[u8]) -> laravel::Result<Cookie> {
    let lifetime = laravel::config().session.lifetime.as_secs();
    let expires = laravel::now().timestamp().as_second() + i64::try_from(lifetime).unwrap_or(i64::MAX);
    let claims = json!({"sub": user_id, "csrf": csrf_token, "exp": expires});
    let token = jsonwebtoken::encode(&Header::new(Algorithm::HS256), &claims, &EncodingKey::from_secret(key))?;
    let expires_at = laravel::time::Timestamp::from_second(expires).map_err(laravel::Error::from)?;

    Ok(Cookie::new(COOKIE, token).expires(expires_at))
}

/// `TokenGuard::authenticateViaCookie` on a request without a bearer token: the cookie's user,
/// or `None` when the cookie is missing, does not decrypt or verify, has expired, or its CSRF
/// token is not the request's.
pub async fn user(request: &Request) -> laravel::Result<Option<User>> {
    let Some(sent) = request.cookie(COOKIE) else {
        return Ok(None);
    };
    let encrypter = request.encrypter()?;
    let Some(jwt) = unprefixed(encrypter.decrypt_string(&sent).ok()) else {
        return Ok(None);
    };
    let Some(claims) = verified(&jwt, encrypter.key(), laravel::now().timestamp().as_second()) else {
        return Ok(None);
    };
    let csrf = match request.header("x-csrf-token").filter(|token| !token.is_empty()) {
        Some(token) => Some(token.to_owned()),
        None => request
            .header("x-xsrf-token")
            .filter(|header| !header.is_empty())
            .and_then(|header| unprefixed(encrypter.decrypt_string(header).ok())),
    };
    let matches = match (claims.get("csrf").and_then(Value::as_str), csrf) {
        (Some(expected), Some(sent)) => bool::from(expected.as_bytes().ct_eq(sent.as_bytes())),
        _ => false,
    };
    if !matches {
        return Ok(None);
    }
    let id = match claims.get("sub") {
        Some(Value::Number(number)) => number.as_i64(),
        Some(Value::String(text)) => text.trim().parse().ok(),
        _ => None,
    };

    Ok(match id {
        Some(id) => User::find(id).await?,
        None => None,
    })
}

fn unprefixed(decrypted: Option<String>) -> Option<String> {
    decrypted.and_then(|value| value.get(COOKIE_PREFIX..).map(str::to_owned))
}

/// `JWT::decode` with the key: a valid HS256 signature, and `exp`, when present, still ahead
/// (firebase/php-jwt rejects from the second of `exp` on); then Passport's own check of the
/// legacy `expiry` claim, both against `now` in Unix seconds.
fn verified(jwt: &str, key: &[u8], now: i64) -> Option<Map<String, Value>> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.required_spec_claims.clear();
    validation.validate_exp = false;
    let claims = jsonwebtoken::decode::<Map<String, Value>>(jwt, &DecodingKey::from_secret(key), &validation)
        .ok()?
        .claims;
    let passed = |claim: &str| claims.get(claim).and_then(Value::as_i64).is_some_and(|at| now >= at);

    (!passed("exp") && !passed("expiry")).then_some(claims)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expired_and_forged_tokens_do_not_verify() {
        let key = [7u8; 32];
        let sign = |claims: Value, key: &[u8]| {
            jsonwebtoken::encode(&Header::new(Algorithm::HS256), &claims, &EncodingKey::from_secret(key)).unwrap()
        };
        let now = 1_700_000_000;
        let future = now + 600;

        assert!(verified(&sign(json!({"sub": 1, "csrf": "t", "exp": future}), &key), &key, now).is_some());
        assert!(
            verified(
                &sign(json!({"sub": 1, "csrf": "t", "exp": future - 1200}), &key),
                &key,
                now
            )
            .is_none()
        );
        assert!(
            verified(
                &sign(json!({"sub": 1, "csrf": "t", "expiry": future - 1200}), &key),
                &key,
                now
            )
            .is_none()
        );
        assert!(
            verified(
                &sign(json!({"sub": 1, "csrf": "t", "exp": future}), &[8u8; 32]),
                &key,
                now
            )
            .is_none()
        );
    }
}
