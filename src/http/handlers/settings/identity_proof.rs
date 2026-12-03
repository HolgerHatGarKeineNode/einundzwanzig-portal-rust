//! The proof step of `settings.link-identity` (`proveNostr`): a kind-22242 event signed for the
//! session's challenge with the merge intent. The proven npub is kept in the session, never sent
//! back by the client.

use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde_json::Value;

use super::link_identity::{CHALLENGE, CHALLENGE_EXPIRES_AT, MERGE_INTENT, NOSTR_PROFILE, VERIFIED_NPUB};
use crate::localization;
use crate::login::nostr;

#[laravel::input]
#[validate(authenticated)]
pub struct SignedEvent {
    event: Option<Value>,
}

/// An expired challenge is replaced (the next page view issues it); an event without the intent
/// keeps it. A failed signature answers `auth.failed` on `email`, as `NostrLogin::verifyEvent` did.
pub async fn store(input: ValidRequest<SignedEvent>) -> laravel::Result<Redirect> {
    let (form, request) = input.into_parts();
    let session = request.session()?;

    let expires_at = session.get::<i64>(CHALLENGE_EXPIRES_AT).unwrap_or(0);
    let expected = session
        .get::<String>(CHALLENGE)
        .filter(|challenge| !challenge.is_empty() && expires_at >= laravel::now().timestamp().as_second());
    let Some(expected) = expected else {
        session.forget(CHALLENGE);
        session.forget(CHALLENGE_EXPIRES_AT);
        invalid!(nostr => localization::trans("Die Signatur-Anfrage ist abgelaufen. Bitte erneut versuchen.").await?);
    };

    let event = form.event.unwrap_or(Value::Null);
    if event.get("content").and_then(Value::as_str) != Some(MERGE_INTENT) {
        invalid!(nostr => localization::trans("Die Signatur passt nicht zu dieser Aktion. Bitte erneut mit Nostr signieren.").await?);
    }
    let Ok(npub) = nostr::verify_event(&event, &expected) else {
        invalid!(email => localization::trans("auth.failed").await?);
    };

    session.forget(CHALLENGE);
    session.forget(CHALLENGE_EXPIRES_AT);
    session.forget(NOSTR_PROFILE);
    session.put(VERIFIED_NPUB, &npub);

    Ok(Redirect::back())
}

/// `Abbrechen`: the PHP button reloaded the page, which dropped the confirm step. The proof is
/// forgotten here, so the reload shows the first step again.
pub async fn destroy(
    Authenticated(_user): Authenticated<crate::models::User>,
    request: Request,
) -> laravel::Result<Redirect> {
    let session = request.session()?;
    session.forget(VERIFIED_NPUB);
    session.forget(NOSTR_PROFILE);

    Ok(Redirect::back())
}
