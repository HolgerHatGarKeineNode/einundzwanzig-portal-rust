//! LNURL-auth, the PHP app's `LnurlAuthController` and the login page's `checkAuth` poll.

use laravel::auth::Auth;
use laravel::cache;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{INTENDED, error, intended, session_country};
use crate::http::redirect_page::RedirectPage;
use crate::localization;
use crate::login::lnurl::{self, Verdict};
use crate::login::{self, LIGHTNING_K1, is_hex, is_k1, recent_login_key};
use crate::models::{LoginKey, User};
use crate::php;

/// `checkAuth`, polled every four seconds: once a wallet signed the page's `k1`, the URL that
/// completes the login, else `null`.
pub async fn show(request: Request) -> laravel::Result<Response> {
    let k1 = request.session()?.get::<String>(LIGHTNING_K1);
    let url = match k1 {
        Some(k1) if recent_login_key(&k1).await?.is_some() => {
            Some(crate::http::url::to(&format!("auth/complete-lightning/{k1}")))
        }
        _ => None,
    };

    Ok(Json(json!({ "url": url })).into_response())
}

/// `completeLogin`: the `k1` must be this browser's (login CSRF) and signed within five minutes;
/// the `k1` is spent, so a replayed wallet callback signs nobody in again. A user without a Nostr
/// identity goes on to link one, unless a page was waiting for the login.
pub async fn complete(auth: Auth<User>, Params(k1): Params<String>, request: Request) -> laravel::Result<Response> {
    if !is_k1(&k1) {
        return Err(laravel::abort_with(404, ""));
    }
    let to_login = || Ok(RedirectPage::to(crate::http::url::to("login")).into_response());

    let Some(login_key) = recent_login_key(&k1).await? else {
        return to_login();
    };
    let Some(mut user) = User::find(login_key.user_id).await? else {
        return to_login();
    };
    let session = request.session()?;
    let own_k1 = session.get::<String>(LIGHTNING_K1).unwrap_or_default();
    if !bool::from(subtle::ConstantTimeEq::ct_eq(own_k1.as_bytes(), k1.as_bytes())) {
        return to_login();
    }
    if !login::spend_k1(&k1).await? {
        return to_login();
    }

    let was_waiting = session.has(INTENDED);
    // The controller put the language of before the login back after `Login`'s listeners ran,
    // so only their `locale` and the account's `lang_country` outlive the login.
    let lang_country = session.get::<String>("lang_country");
    auth.login(&user).await?;
    login::apply_language(session, &mut user).await?;
    session.put(
        "lang_country",
        lang_country.unwrap_or_else(|| localization::Domain::current().country),
    );
    LoginKey::query().filter(LoginKey::k1.eq(&k1)).delete().await?;

    let country = php::route_parameter(&session_country(&request)?);
    if !was_waiting && user.nostr.is_none() {
        return Ok(
            RedirectPage::to(crate::http::url::to(&format!("{country}/settings/link-identity"))).into_response(),
        );
    }

    let target = intended(&request, crate::http::url::to(&format!("{country}/dashboard")))?;
    Ok(RedirectPage::to(target).into_response())
}

#[laravel::query]
pub struct Callback {
    k1: Option<Value>,
    sig: Option<Value>,
    key: Option<Value>,
}

/// `GET /api/lnurl-auth-callback`, the wallet's answer (LUD-04). Every failure is a `400` with
/// the PHP controller's `reason`.
pub async fn callback(Query(input): Query<Callback>) -> Response {
    let text = |value: &Option<Value>| match value {
        Some(Value::String(text)) => Some(text.trim().to_owned()).filter(|text| !text.is_empty()),
        _ => None,
    };
    let (Some(k1), Some(sig), Some(key)) = (text(&input.k1), text(&input.sig), text(&input.key)) else {
        return error("Invalid request parameters");
    };
    // `size:64`, `min:64|max:66` count characters, then `ctype_xdigit`.
    if k1.chars().count() != 64 || !(64..=66).contains(&key.chars().count()) || !is_hex(&k1) || !is_hex(&key) {
        return error("Invalid request parameters");
    }

    if let Some(reason) = lnurl::verify(&k1, &sig, &key).reason() {
        if reason == Verdict::NotVerified.reason().unwrap_or_default() {
            tracing::warn!(k1, public_key = key, "LNURL auth verification failed");
        }
        return error(reason);
    }

    match sign_in(&k1, &key).await {
        Ok(None) => Json(json!({ "status": "OK" })).into_response(),
        Ok(Some(reason)) => error(reason),
        Err(failure) => {
            tracing::error!(error = %failure, "LNURL auth unexpected error");
            error(Verdict::Unreadable.reason().unwrap_or_default())
        }
    }
}

/// The user of the key, refused while their Lightning login is retired, else the `LoginKey`
/// the login page polls for.
async fn sign_in(k1: &str, key: &str) -> laravel::Result<Option<&'static str>> {
    let user = lnurl::find_or_create_user(k1, key).await?;
    if user.lightning_retired_at.is_some() {
        cache::put(&retired_key(k1), true, 300.seconds()).await?;
        return Ok(Some("Lightning login retired — please sign in with Nostr"));
    }

    crate::login::record_login_key(k1, user.id).await?;
    Ok(None)
}

fn retired_key(k1: &str) -> String {
    format!("lnurl:retired:{k1}")
}

#[laravel::input]
#[validate(anyone)]
pub struct CheckError {
    k1: Option<Value>,
    elapsed_seconds: Option<Value>,
}

/// `POST /api/check-auth-error`, polled by the login page: why the wallet's login failed, if it
/// did.
pub async fn check_error(Valid(input): Valid<CheckError>) -> laravel::Result<Response> {
    let k1 = php::truthy(input.k1.as_ref().and_then(Value::as_str)).map(str::to_owned);
    let Some(k1) = k1 else {
        return Ok(Json(json!({ "error": null })).into_response());
    };

    if cache::pull::<bool>(&retired_key(&k1)).await? == Some(true) {
        // The PHP route had no `SetApiLocale`, so it spoke the app locale.
        localization::set_translator_locale(&localization::locale());
        let error =
            localization::trans("Dieser Lightning-Zugang wurde zu Nostr migriert. Bitte melde dich mit Nostr an.")
                .await?;
        return Ok(Json(json!({ "error": error })).into_response());
    }
    if recent_login_key(&k1).await?.is_some() {
        return Ok(Json(json!({ "error": null })).into_response());
    }

    let elapsed = match &input.elapsed_seconds {
        Some(Value::Number(number)) => number.as_f64().unwrap_or(0.0),
        Some(Value::String(text)) => php::numeric(text).unwrap_or(0.0),
        _ => 0.0,
    };
    let error = (elapsed >= 300.0).then_some("Session expired. Please try again.");

    Ok(Json(json!({ "error": error })).into_response())
}
