//! The login page (`livewire/auth/login.blade.php`) and its Nostr sign-in. The page issues a
//! NIP-07 challenge and a Lightning `k1`, both kept in the session.

use laravel::auth::Auth;
use laravel::inertia::{self, Page};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde::Serialize;
use serde_json::Value;

use super::{intended, lightning_qr_code};
use crate::http::pages::choosers::{self, LanguageOption};
use crate::http::pages::{Seo, Visit, seo};
use crate::localization;
use crate::login::nostr::{self, Relay, SESSION_CHALLENGE, SESSION_CHALLENGE_EXPIRES_AT};
use crate::login::nostr_profile::FetchNostrProfile;
use crate::login::{self, CHALLENGE_TTL_SECONDS, LIGHTNING_K1, lnurl};
use crate::models::User;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LoginPage {
    seo: Seo,
    nostr_challenge: String,
    lnurl: String,
    qr_code: String,
    lightning_status_url: String,
    check_error_url: String,
    nostr_login_url: String,
    k1: String,
    languages: Vec<LanguageOption>,
}

/// `mount()`: a fresh NIP-07 challenge, valid for five minutes, and a fresh Lightning `k1`.
#[laravel::auth::page(login)]
pub async fn show(request: Request) -> laravel::Result<Page> {
    let visit = Visit::of(&request).await?;
    let session = request.session()?;

    let challenge = login::challenge();
    session.put(SESSION_CHALLENGE, &challenge);
    session.put(
        SESSION_CHALLENGE_EXPIRES_AT,
        laravel::now().timestamp().as_second() + CHALLENGE_TTL_SECONDS,
    );
    let k1 = login::challenge();
    session.put(LIGHTNING_K1, &k1);
    let lnurl = lnurl::encode(&lnurl::callback_url(&k1));

    Ok(inertia::render(
        "Auth/Login",
        LoginPage {
            seo: Seo::new(&visit, seo::LOGIN).await?,
            nostr_challenge: challenge,
            qr_code: lightning_qr_code(&lnurl),
            lnurl,
            lightning_status_url: crate::http::url::to("login/lightning"),
            check_error_url: crate::http::url::to("api/check-auth-error"),
            nostr_login_url: crate::http::url::to("login/nostr"),
            k1,
            languages: choosers::languages(),
        },
    ))
}

/// The signed event the page's `nostrLoggedIn` listener received.
#[laravel::input]
#[validate(anyone)]
pub struct SignedEvent {
    signed_event: Option<Value>,
}

/// `loginListener`: the event must answer the session's unexpired challenge, which is then spent.
/// A failure keeps the challenge, as in the PHP app, and reports `auth.failed` on `email`, or a
/// reload hint for an event without a `relay` tag.
pub async fn store(auth: Auth<User>, input: ValidRequest<SignedEvent>) -> laravel::Result<Response> {
    let (form, request) = input.into_parts();
    let session = request.session()?;
    let failed = localization::trans("auth.failed").await?;

    let expires_at = session.get::<i64>(SESSION_CHALLENGE_EXPIRES_AT).unwrap_or(0);
    let expected = session
        .get::<String>(SESSION_CHALLENGE)
        .filter(|challenge| !challenge.is_empty() && expires_at >= laravel::now().timestamp().as_second());
    let Some(expected) = expected else {
        session.forget(SESSION_CHALLENGE);
        session.forget(SESSION_CHALLENGE_EXPIRES_AT);
        invalid!(email => failed);
    };

    let event = form.signed_event.unwrap_or(Value::Null);
    let Ok(npub) = nostr::verify_event(&event, &expected) else {
        invalid!(email => failed);
    };
    // Unlike the PHP app, the event must name the portal (NIP-42 `relay`), so a relay AUTH a
    // client signed for someone else's relay is no login here. A page cached from before that
    // sends no tag and is asked to reload.
    match nostr::relay(&event) {
        Relay::Portal(_) => {}
        Relay::Missing => {
            invalid!(email => localization::trans("Die Anmeldeseite ist veraltet. Bitte lade die Seite neu und melde dich erneut an.").await?);
        }
        Relay::Foreign(host) => {
            tracing::warn!(relay_host = host, "Nostr login event signed for a foreign relay");
            invalid!(email => failed);
        }
    }
    session.forget(SESSION_CHALLENGE);
    session.forget(SESSION_CHALLENGE_EXPIRES_AT);

    let mut user = nostr::find_or_create_user(&npub).await?;
    FetchNostrProfile::for_user(&user).dispatch().await?;
    auth.login(&user).await?;
    login::apply_language(session, &mut user).await?;

    let fallback = format!(
        "/{}/dashboard",
        crate::php::route_parameter(&super::session_country(&request)?)
    );
    Ok(Redirect::to(intended(&request, fallback)?).into_response())
}
