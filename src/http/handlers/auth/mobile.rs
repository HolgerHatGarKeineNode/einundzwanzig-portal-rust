//! The mobile app's browser sign-in (`livewire/auth/mobile-login.blade.php` and the web half of
//! `MobileAuthController`): a Lightning QR code or the Amber launcher, then a page that hands a
//! fresh Sanctum token to the app through the `einundzwanzig://auth` deep link.

use laravel::auth::Auth;
use laravel::inertia::{self, Page};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::lightning_qr_code;
use crate::http::redirect_page::RedirectPage;
use crate::login::nostr_profile::FetchNostrProfile;
use crate::login::{self, is_hex, is_k1, lnurl, nostr, recent_login_key};
use crate::models::{LoginKey, PersonalAccessToken, User};
use crate::php;

pub const ALLOWED_REDIRECT_URIS: [&str; 1] = ["einundzwanzig://auth"];
pub const DEFAULT_DEVICE_NAME: &str = "EINUNDZWANZIG Mobile App";

/// The session key of the app's redirect URI and device name, `mobile_auth`.
const MOBILE_AUTH: &str = "mobile_auth";
/// The `k1` of the mobile page's Lightning QR code. The PHP app kept it in the component only.
const MOBILE_K1: &str = "mobile_auth_k1";

#[derive(Serialize, Deserialize, Default)]
struct MobileAuth {
    redirect_uri: Option<String>,
    device_name: Option<String>,
}

#[laravel::query]
pub struct MobileQuery {
    redirect_uri: Option<Value>,
    device_name: Option<Value>,
}

/// `str((string) $name)->limit(64, '')->whenEmpty(fn () => str(DEFAULT_DEVICE_NAME))`, where a
/// missing query value is the default name.
pub fn device_name(requested: Option<&Value>) -> String {
    let requested = requested.map_or_else(
        || DEFAULT_DEVICE_NAME.to_owned(),
        |value| php::query_string(Some(value)),
    );
    let name: String = requested.chars().take(64).collect();

    if name.is_empty() {
        DEFAULT_DEVICE_NAME.to_owned()
    } else {
        name
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MobileLoginPage {
    /// The signed-in user's name, who may connect the app with one click; `null` for a guest.
    user_name: Option<String>,
    device_name: String,
    lnurl: Option<String>,
    qr_code: Option<String>,
    status_url: String,
    confirm_url: String,
    switch_account_url: String,
}

/// `GET /auth/mobile`: only the app's own redirect URI is accepted. A guest gets a Lightning QR
/// code, a signed-in user a button that connects the app to their account.
pub async fn show(auth: Auth<User>, Query(query): Query<MobileQuery>, request: Request) -> laravel::Result<Page> {
    let redirect_uri = query.redirect_uri.as_ref().map_or_else(
        || ALLOWED_REDIRECT_URIS[0].to_owned(),
        |value| php::query_string(Some(value)),
    );
    if !ALLOWED_REDIRECT_URIS.contains(&redirect_uri.as_str()) {
        return Err(laravel::abort_with(403, "Invalid redirect_uri"));
    }

    let device = device_name(query.device_name.as_ref());
    let session = request.session()?;
    session.put(
        MOBILE_AUTH,
        MobileAuth {
            redirect_uri: Some(redirect_uri),
            device_name: Some(device.clone()),
        },
    );

    let user = auth.user().await?;
    let mut lnurl = None;
    if user.is_none() {
        let k1 = login::challenge();
        session.put(MOBILE_K1, &k1);
        lnurl = Some(lnurl::encode(&lnurl::callback_url(&k1)));
    }

    Ok(inertia::render(
        "Auth/MobileLogin",
        MobileLoginPage {
            user_name: user.map(|user| user.name),
            device_name: device,
            qr_code: lnurl.as_deref().map(lightning_qr_code),
            lnurl,
            status_url: crate::http::url::to("auth/mobile/status"),
            confirm_url: crate::http::url::to("auth/mobile/confirm"),
            switch_account_url: crate::http::url::to("auth/mobile/switch-account"),
        },
    ))
}

/// The mobile page's `checkAuth` poll: the completion URL once a wallet signed its `k1`.
pub async fn status(request: Request) -> laravel::Result<Response> {
    let k1 = request.session()?.get::<String>(MOBILE_K1);
    let mut url = None;
    if let Some(k1) = k1
        && recent_login_key(&k1).await?.is_some()
    {
        url = Some(crate::http::url::to(&format!("auth/mobile/complete/{k1}")));
    }

    Ok(Json(json!({ "url": url })).into_response())
}

/// `switchAccount`: signed out, the session invalidated, back to the page with the app's request.
/// `route()` builds its query with RFC 3986 encoding, so a space is `%20`, not `+`.
pub async fn switch_account(auth: Auth<User>, request: Request) -> laravel::Result<RedirectPage> {
    let mobile_auth = request.session()?.get::<MobileAuth>(MOBILE_AUTH).unwrap_or_default();
    auth.logout().await?;

    let query = format!(
        "redirect_uri={}&device_name={}",
        php::rawurlencode(mobile_auth.redirect_uri.as_deref().unwrap_or_default()),
        php::rawurlencode(mobile_auth.device_name.as_deref().unwrap_or_default()),
    );
    Ok(RedirectPage::to(crate::http::url::to(&format!("auth/mobile?{query}"))))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NostrLaunchPage {
    k1: String,
    callback_url: String,
}

/// `nostrLauncher`: remembers the app's device and fires Amber (NIP-55) with a fresh `k1`, which
/// Amber returns, with the signed event, to `einundzwanzig://signed/<k1>/`.
pub async fn nostr_launcher(Query(query): Query<MobileQuery>, request: Request) -> laravel::Result<Page> {
    request.session()?.put(
        MOBILE_AUTH,
        MobileAuth {
            redirect_uri: Some(ALLOWED_REDIRECT_URIS[0].to_owned()),
            device_name: Some(device_name(query.device_name.as_ref())),
        },
    );
    let k1 = login::challenge();

    Ok(inertia::render(
        "Auth/MobileNostrLaunch",
        NostrLaunchPage {
            callback_url: format!("einundzwanzig://signed/{k1}/"),
            k1,
        },
    ))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HandoffPage {
    deep_link: String,
}

#[laravel::query]
pub struct HandoffQuery {
    token: Option<Value>,
}

/// `GET /app/auth`: the App Link fallback page for a token the app was already given.
pub async fn handoff(Query(query): Query<HandoffQuery>) -> laravel::Result<Response> {
    let token = php::query_string(query.token.as_ref());
    if token.is_empty() {
        return Ok(to_mobile_login().into_response());
    }

    Ok(handoff_page(&token).into_response())
}

/// `GET /auth/mobile/signed/{payload}`: Amber's web fallback, the `k1` and then the URL-encoded
/// signed event. The event logs in its author and the page hands the app a token. The `k1` is
/// spent here, so the `LoginKey` left for the polling page completes nothing more.
pub async fn signed(Params(payload): Params<String>, request: Request) -> laravel::Result<Response> {
    let Some(k1) = payload.get(..64).filter(|k1| is_hex(k1)) else {
        return Ok(to_mobile_login().into_response());
    };
    if payload.len() <= 64 {
        return Ok(to_mobile_login().into_response());
    }
    let event = serde_json::from_str::<Value>(payload[64..].trim_start_matches('/')).unwrap_or(Value::Null);
    let Ok(npub) = nostr::verify_event(&event, k1) else {
        tracing::warn!(k1, "NIP-55 signed callback verification failed");
        return Ok(to_mobile_login().into_response());
    };
    if nostr::refuses_foreign_relay(&event, "auth/mobile/signed") || !login::spend_k1(k1).await? {
        return Ok(to_mobile_login().into_response());
    }

    let user = nostr::find_or_create_user(&npub).await?;
    FetchNostrProfile::for_user(&user).dispatch().await?;
    crate::login::record_login_key(k1, user.id).await?;

    Ok(issue_handoff(&user, &request).await?.into_response())
}

/// `GET /auth/mobile/complete/{k1}`: the user whose wallet or signer answered `k1` within five
/// minutes gets a token. Unlike the PHP app, the `k1` is spent, so a leaked `k1`, a replayed
/// callback or a second completion running in parallel mints no second token. The status poll
/// only reads, so it keeps answering until this completion.
pub async fn complete(Params(k1): Params<String>, request: Request) -> laravel::Result<Response> {
    if !is_k1(&k1) {
        return Err(laravel::abort_with(404, ""));
    }
    let Some(login_key) = recent_login_key(&k1).await? else {
        return Ok(to_mobile_login().into_response());
    };
    let Some(user) = User::find(login_key.user_id).await? else {
        return Ok(to_mobile_login().into_response());
    };
    if !login::spend_k1(&k1).await? {
        return Ok(to_mobile_login().into_response());
    }
    LoginKey::query().filter(LoginKey::k1.eq(&k1)).delete().await?;

    Ok(issue_handoff(&user, &request).await?.into_response())
}

/// `POST /auth/mobile/confirm`: a signed-in user connects the app to their account.
pub async fn confirm(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    Ok(issue_handoff(&user, &request).await?.into_response())
}

/// `handoffResponse`: a token for the device the session remembered, spent with it.
async fn issue_handoff(user: &User, request: &Request) -> laravel::Result<Page> {
    let mobile_auth = request.session()?.pull::<MobileAuth>(MOBILE_AUTH).unwrap_or_default();
    let device = device_name(mobile_auth.device_name.map(Value::String).as_ref());
    let token = PersonalAccessToken::issue_for_device(user, &device).await?;

    Ok(handoff_page(&token))
}

fn handoff_page(token: &str) -> Page {
    inertia::render(
        "Auth/AppHandoff",
        HandoffPage {
            deep_link: format!("{}?token={}", ALLOWED_REDIRECT_URIS[0], php::urlencode(token)),
        },
    )
}

fn to_mobile_login() -> RedirectPage {
    RedirectPage::to(crate::http::url::to("auth/mobile"))
}
