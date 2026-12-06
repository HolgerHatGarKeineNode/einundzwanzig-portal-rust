//! The mobile app's API half of `MobileAuthController`: a NIP-55-signed login event traded for a
//! Sanctum token, the challenge for it, the signer callback, and logging out a device.

use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use super::error;
use super::mobile::{DEFAULT_DEVICE_NAME, device_name};
use crate::http::guards::bearer_token;
use crate::localization;
use crate::login::nostr_profile::FetchNostrProfile;
use crate::login::{self, CHALLENGE_TTL_SECONDS, is_hex, nostr};
use crate::models::{PersonalAccessToken, User};
use crate::php;

#[laravel::query]
pub struct SignerCallback {
    k1: Option<Value>,
    event: Option<Value>,
}

/// `GET /api/nostr-login-callback`: Amber's answer with `k1` and the signed event as JSON. A valid
/// event leaves the `LoginKey` the mobile page polls for.
pub async fn nostr_callback(Query(input): Query<SignerCallback>) -> laravel::Result<Response> {
    let k1 = php::query_string(input.k1.as_ref());
    if k1.len() != 64 || !is_hex(&k1) {
        return Ok(error("Invalid k1"));
    }
    let event = serde_json::from_str::<Value>(&php::query_string(input.event.as_ref())).unwrap_or(Value::Null);
    let Ok(npub) = nostr::verify_event(&event, &k1) else {
        tracing::warn!(k1, "NIP-55 callback verification failed");
        return Ok(error("Signature was NOT VERIFIED"));
    };
    if nostr::refuses_foreign_relay(&event, "api/nostr-login-callback") {
        return Ok(error("Signature was NOT VERIFIED"));
    }

    let user = nostr::find_or_create_user(&npub).await?;
    FetchNostrProfile::for_user(&user).dispatch().await?;
    crate::login::record_login_key(&k1, user.id).await?;

    Ok(Json(json!({ "status": "OK" })).into_response())
}

/// `GET /api/mobile/nostr/challenge`: a single-use `k1` for [`nostr_token`].
pub async fn challenge() -> laravel::Result<Response> {
    let k1 = nostr::issue_challenge().await?;

    Ok(Json(json!({ "k1": k1, "ttl": CHALLENGE_TTL_SECONDS })).into_response())
}

/// `POST /api/mobile/token`, the released apps' exchange: the event must answer the `k1` the app
/// chose itself. Unlike the PHP app, that `k1` buys one token only, so a captured event can't be
/// traded again; any fresh `k1` still can, which [`nostr_token`]'s server-issued challenge closes.
pub async fn store(Valid(body): Valid<TokenBody>) -> laravel::Result<Response> {
    let input = TokenRequest::validate(body).await?;
    if !is_hex(&input.k1) {
        return Ok(error("Invalid k1"));
    }

    input.exchange("api/mobile/token", "Signature was NOT VERIFIED").await
}

/// `POST /api/mobile/nostr/token`: as [`store`], with a `k1` from [`challenge`], spent here.
pub async fn nostr_token(Valid(body): Valid<TokenBody>) -> laravel::Result<Response> {
    let input = TokenRequest::validate(body).await?;
    if !is_hex(&input.k1) {
        return Ok(error("Invalid k1"));
    }
    if !nostr::consume_challenge(&input.k1).await? {
        return Ok(error("Unknown or expired challenge"));
    }

    input
        .exchange("api/mobile/nostr/token", "Unknown or expired challenge")
        .await
}

/// `DELETE /api/mobile/token`: the bearer token of this request is revoked.
pub async fn destroy(Authenticated(_user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    if let Some(bearer) = bearer_token(&request)
        && let Some(token) = PersonalAccessToken::find_by_bearer(bearer).await?
    {
        tracing::info!(device_name = token.name, "Mobile token revoked");
        token.delete().await?;
    }

    Ok(Json(json!({ "status": "OK" })).into_response())
}

/// The body of both token routes, checked by hand in [`TokenRequest::validate`] so a wrong type
/// gets Laravel's message rather than a deserialization error.
#[laravel::input]
#[validate(anyone)]
pub struct TokenBody {
    k1: Option<Value>,
    event: Option<Value>,
    device_name: Option<Value>,
}

/// `k1` `required|string|size:64`, `event` `required|array`, `device_name`
/// `nullable|string|max:64`, with Laravel's messages in the request's language.
struct TokenRequest {
    k1: String,
    event: Value,
    device_name: Option<String>,
}

impl TokenRequest {
    async fn validate(body: TokenBody) -> laravel::Result<Self> {
        let mut errors = InvalidInput::new();

        let k1 = present(body.k1.as_ref());
        let k1_error = match k1 {
            None => Some(message("validation.required", "k1", &[]).await?),
            Some(Value::String(k1)) if k1.chars().count() != 64 => {
                Some(message("validation.size.string", "k1", &[("size", "64")]).await?)
            }
            Some(Value::String(_)) => None,
            Some(_) => Some(message("validation.string", "k1", &[]).await?),
        };
        let event = present(body.event.as_ref());
        let event_error = match event {
            None => Some(message("validation.required", "event", &[]).await?),
            Some(Value::Array(_) | Value::Object(_)) => None,
            Some(_) => Some(message("validation.array", "event", &[]).await?),
        };
        let device = present(body.device_name.as_ref());
        let device_error = match device {
            Some(Value::String(name)) if name.chars().count() > 64 => {
                Some(message("validation.max.string", "device name", &[("max", "64")]).await?)
            }
            None | Some(Value::String(_)) => None,
            Some(_) => Some(message("validation.string", "device name", &[]).await?),
        };
        for (field, error) in [("k1", k1_error), ("event", event_error), ("device_name", device_error)] {
            if let Some(error) = error {
                errors.add(field, error);
            }
        }
        if !errors.is_empty() {
            return Err(errors.into());
        }

        Ok(Self {
            k1: k1.and_then(Value::as_str).unwrap_or_default().to_owned(),
            event: event.cloned().unwrap_or(Value::Null),
            device_name: device.and_then(Value::as_str).map(str::to_owned),
        })
    }

    /// The event logs in (or creates) its author, who gets a token for this device. A `k1` that
    /// already bought a token answers as `spent`, the endpoint's reason for an expired one.
    async fn exchange(self, endpoint: &str, spent: &str) -> laravel::Result<Response> {
        let Ok(npub) = nostr::verify_event(&self.event, &self.k1) else {
            tracing::warn!(k1 = self.k1, "Mobile token exchange verification failed");
            return Ok(error("Signature was NOT VERIFIED"));
        };
        if nostr::refuses_foreign_relay(&self.event, endpoint) {
            return Ok(error("Signature was NOT VERIFIED"));
        }
        if !login::spend_k1(&self.k1).await? {
            return Ok(error(spent));
        }
        let user = nostr::find_or_create_user(&npub).await?;
        FetchNostrProfile::for_user(&user).dispatch().await?;
        let device = device_name(Some(&Value::String(
            self.device_name.unwrap_or_else(|| DEFAULT_DEVICE_NAME.to_owned()),
        )));
        let token = PersonalAccessToken::issue_for_device(&user, &device).await?;

        Ok(Json(json!({ "token": token, "user": { "id": user.id, "name": user.name } })).into_response())
    }
}

/// A field `required` and `nullable` see as given: not missing, not `null`, not a blank string.
fn present(value: Option<&Value>) -> Option<&Value> {
    value.filter(|value| match value {
        Value::Null => false,
        Value::String(text) => !text.trim().is_empty(),
        Value::Array(items) => !items.is_empty(),
        // `{}` decodes to an empty PHP array, which `required` rejects.
        Value::Object(fields) => !fields.is_empty(),
        _ => true,
    })
}

async fn message(key: &str, attribute: &str, replace: &[(&str, &str)]) -> laravel::Result<String> {
    let mut replace = replace.to_vec();
    replace.push(("attribute", attribute));

    localization::trans_with(key, &replace).await
}
