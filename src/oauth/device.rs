//! Passport's device authorization grant: `POST /oauth/device/code` issues a code, the token
//! endpoint answers its polling. The PHP app binds no device views, so its user-facing device
//! pages fail and no device code is ever approved there.

use laravel::prelude::*;
use laravel::time::SignedDuration;
use serde_json::{Map, Value, json};

use super::tokens::{Grant, active_client, basic_user, issue, split_scopes, supports_grant};
use super::{OAuthError, has_scope, parameter, unique_identifier, whole_seconds};
use crate::models::{PassportClient, PassportDeviceCode};

pub const DEVICE_CODE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";

/// `new DateInterval('PT10M')` of Passport's device code grant.
const DEVICE_CODE_TTL: SignedDuration = SignedDuration::from_mins(10);
/// The polling interval Passport configures, in seconds.
const INTERVAL: i64 = 5;
const USER_CODE_CHARACTERS: &[u8; 20] = b"BCDFGHJKLMNPQRSTVWXZ";

/// `respondToDeviceAuthorizationRequest`.
pub async fn issue_code(body: &Map<String, Value>, authorization: Option<&str>) -> laravel::Result<Response> {
    Ok(match issued_code(body, authorization).await? {
        Ok(response) => response,
        Err(error) => error.into_response(false),
    })
}

async fn issued_code(
    body: &Map<String, Value>,
    authorization: Option<&str>,
) -> laravel::Result<Result<Response, OAuthError>> {
    let client_id = match parameter(body, "client_id", basic_user(authorization).as_deref()) {
        Ok(Some(client_id)) => client_id,
        Ok(None) => return Ok(Err(OAuthError::invalid_request("client_id", None))),
        Err(error) => return Ok(Err(error)),
    };
    let Some(client) = active_client(&client_id).await? else {
        return Ok(Err(OAuthError::invalid_client(authorization)));
    };
    if !supports_grant(&client, DEVICE_CODE_GRANT) {
        return Ok(Err(OAuthError::unauthorized_client()));
    }
    let scopes = match parameter(body, "scope", Some("")) {
        Ok(scope) => split_scopes(scope.as_deref()),
        Err(error) => return Ok(Err(error)),
    };
    if let Some(unknown) = scopes.iter().find(|scope| !has_scope(scope)) {
        return Ok(Err(OAuthError::invalid_scope(unknown, None)));
    }

    let now = laravel::now().timestamp();
    let expires_at = now + DEVICE_CODE_TTL;
    let code = PassportDeviceCode::create()
        .id(unique_identifier())
        .client_id(client.id)
        .user_code(user_code())
        .scopes(crate::php::json::encode_escaped(&json!(scopes)))
        .revoked(false)
        .expires_at(Some(whole_seconds(expires_at)))
        .await?;
    let verification_uri = crate::http::url::to("oauth/device");
    let body = json!({
        "device_code": code.id,
        "user_code": code.user_code,
        "verification_uri": verification_uri,
        "expires_in": expires_at.as_second() - now.as_second(),
        "verification_uri_complete": format!("{verification_uri}?user_code={}", code.user_code),
        "interval": INTERVAL,
    });

    Ok(Ok(Response::new(crate::php::json::encode_escaped(&body))
        .with_header("pragma", "no-cache")
        .with_header("cache-control", "no-store, private")
        .with_header("content-type", "application/json; charset=UTF-8")))
}

/// `generateUserCode`: eight consonants.
fn user_code() -> String {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).expect("the operating system's random source is available");
    // 256 is no multiple of 20; rejection would be exact, the bias of a modulo is below 1/12.
    bytes
        .iter()
        .map(|byte| USER_CODE_CHARACTERS[usize::from(*byte) % USER_CODE_CHARACTERS.len()] as char)
        .collect()
}

/// `validateDeviceCode` and the rest of the device grant's token request.
pub async fn poll(client: &PassportClient, code: &str) -> laravel::Result<Grant> {
    let Some(device) = PassportDeviceCode::query()
        .filter(PassportDeviceCode::id.eq(code) & PassportDeviceCode::revoked.eq(false))
        .first()
        .await?
    else {
        return Ok(Err(OAuthError::invalid_grant_plain()));
    };
    let now = laravel::now().timestamp();
    if device
        .expires_at
        .is_some_and(|expires_at| now.as_second() > expires_at.as_second())
    {
        return Ok(Err(OAuthError::expired_token("device_code")));
    }
    if device.client_id != client.id {
        return Ok(Err(OAuthError::invalid_request(
            "device_code",
            Some("Device code was not issued to this client"),
        )));
    }

    let Some(user_id) = device.user_id else {
        let too_soon = device
            .last_polled_at
            .is_some_and(|polled| polled.as_second() + INTERVAL > now.as_second());
        PassportDeviceCode::query()
            .filter(PassportDeviceCode::id.eq(&device.id))
            .update()
            .last_polled_at(Some(whole_seconds(now)))
            .await?;
        return Ok(Err(if too_soon {
            OAuthError::slow_down()
        } else {
            OAuthError::authorization_pending()
        }));
    };
    if device.user_approved_at.is_none() {
        return Ok(Err(OAuthError::access_denied_plain()));
    }

    let scopes: Vec<String> = serde_json::from_str(&device.scopes).unwrap_or_default();
    let scopes: Vec<String> = scopes
        .into_iter()
        .filter(|scope| scope != "*" && has_scope(scope))
        .collect();
    let issued = issue(client, Some(&user_id.to_string()), &scopes).await?;
    PassportDeviceCode::query()
        .filter(PassportDeviceCode::id.eq(&device.id))
        .update()
        .revoked(true)
        .await?;

    Ok(Ok(issued))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_codes_are_eight_consonants() {
        let code = user_code();
        assert_eq!(code.len(), 8);
        assert!(code.bytes().all(|byte| USER_CODE_CHARACTERS.contains(&byte)));
    }
}
