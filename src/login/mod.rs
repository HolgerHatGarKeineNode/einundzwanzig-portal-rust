//! The PHP app's passwordless sign-ins: LNURL-auth with a Lightning wallet, and a signed Nostr
//! event, from a browser extension (NIP-07) or from Amber on Android (NIP-55); and merging the
//! account of one into the other.

pub mod lnurl;
pub mod merge;
pub mod nostr;
pub mod nostr_profile;

/// The two listeners on Laravel's `Login` event, in the order they ran: lang-country's
/// `UserAuthenticated` puts the language stored on the account into the session, then
/// `ApplyChosenLanguageAfterLogin` lets a language the guest picked before signing in win and
/// stores it on the account. A language the locale middleware guessed is no choice.
pub async fn apply_language(
    session: &laravel::session::Session,
    user: &mut crate::models::User,
) -> laravel::Result<()> {
    use crate::localization::{is_allowed_lang_country, set_all_sessions};

    // `null != $user->lang_country`, loosely: an empty string counts as none.
    if let Some(stored) = user.lang_country.clone().filter(|stored| !stored.is_empty()) {
        set_all_sessions(session, &stored);
    }

    let Some(chosen) = session
        .get::<String>("lang_country_chosen")
        .filter(|chosen| is_allowed_lang_country(chosen))
    else {
        return Ok(());
    };
    set_all_sessions(session, &chosen);
    if user.lang_country.as_deref() != Some(chosen.as_str()) {
        user.save_lang_country(&chosen).await?;
    }

    Ok(())
}

/// `LoginKey::updateOrCreate(['k1' => $k1], ['user_id' => $userId])`: the proof that the user
/// answered `k1`, which the polling page turns into a login.
pub async fn record_login_key(k1: &str, user_id: i64) -> laravel::Result<()> {
    use laravel::model::create;

    crate::models::LoginKey::update_or_create(
        crate::models::LoginKey::k1.eq(k1),
        create!(crate::models::LoginKey { user_id: user_id, .. }),
    )
    .await
    .map(drop)
}

/// The `LoginKey` a wallet or signer left for `k1` within the last five minutes.
pub async fn recent_login_key(k1: &str) -> laravel::Result<Option<crate::models::LoginKey>> {
    use crate::models::LoginKey;
    use laravel::prelude::*;

    LoginKey::query()
        .filter(LoginKey::k1.eq(k1) & LoginKey::created_at.ge(laravel::now() - CHALLENGE_TTL_SECONDS.seconds()))
        .first()
        .await
}

/// Spends `k1` at the moment it buys a token or a session: `true` for the first caller only, and
/// `false` for every later or concurrent one, since `cache::add` writes a missing key atomically.
/// Unlike the PHP app, a `k1` buys one login, whichever endpoint it comes through.
///
/// A Nostr event is stale ten minutes after it was signed at the latest, but a wallet's LNURL
/// signature carries no time at all and could be replayed whenever it leaked, so a spent `k1`
/// stays spent for 30 days.
pub async fn spend_k1(k1: &str) -> laravel::Result<bool> {
    use laravel::prelude::*;

    laravel::cache::add(&format!("login:k1:spent:{k1}"), true, 30.days()).await
}

/// `ctype_xdigit`: not empty, hex digits only, either case.
pub fn is_hex(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// The session key of the `k1` the login page's Lightning QR code carries.
pub const LIGHTNING_K1: &str = "lightning_login_k1";

/// How long a `k1` or a Nostr challenge stays usable, `NostrLogin::CHALLENGE_TTL_SECONDS`.
pub const CHALLENGE_TTL_SECONDS: i64 = 300;

/// A fresh challenge: 32 random bytes as 64 lowercase hex digits, the `k1` of every flow.
pub fn challenge() -> String {
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).expect("the operating system provides randomness");

    hex::encode(bytes)
}

/// A `k1` as the routes accept one, `[a-f0-9]{64}`.
pub fn is_k1(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}
