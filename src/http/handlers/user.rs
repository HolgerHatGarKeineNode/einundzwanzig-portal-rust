use laravel::config::Section;
use laravel::prelude::*;
use serde::Serialize;

use crate::config::services::CipherSweetConfig;
use crate::models::User;
use crate::services::ciphersweet::{CipherSweet, EncryptedField};

/// The token holder's profile, shaped exactly as the PHP app's `GET /api/user`.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    config: Section<CipherSweetConfig>,
) -> laravel::Result<Response> {
    let email = match user.email.as_deref() {
        Some(ciphertext) => Some(email_field(&config)?.decrypt(ciphertext)?),
        None => None,
    };

    let profile = Profile {
        id: user.id,
        is_leader: user.led_meetups().query().exists().await?,
        avatar: avatar_url(&user).await?,
        name: user.name,
        email,
        nostr: user.nostr,
        is_lecturer: user.is_lecturer,
    };

    Ok(Json(profile)
        .into_response()
        .with_header("cache-control", "no-store, private"))
}

#[derive(Serialize)]
struct Profile {
    id: i64,
    name: String,
    email: Option<String>,
    nostr: Option<String>,
    is_lecturer: bool,
    is_leader: bool,
    avatar: String,
}

fn email_field(config: &CipherSweetConfig) -> laravel::Result<EncryptedField> {
    let key = config
        .key
        .as_deref()
        .ok_or_else(|| laravel::Error::msg("CIPHERSWEET_KEY is not set"))?;

    Ok(CipherSweet::from_key(key)?.field("users", "email"))
}

/// Jetstream's `profile_photo_url`: the uploaded photo, or an ui-avatars.com image of the initials.
async fn avatar_url(user: &User) -> laravel::Result<String> {
    if let Some(path) = user.profile_photo_path.as_deref().filter(|path| !path.is_empty()) {
        return laravel::storage::disk("public")?.url(path).await;
    }

    let initials: Vec<String> = user
        .name
        .split(' ')
        .map(|segment| segment.chars().take(1).collect())
        .collect();
    let initials = initials.join(" ");
    let initials = initials.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B']);

    Ok(format!(
        "https://ui-avatars.com/api/?name={}&color=7F9CF5&background=EBF4FF",
        php_urlencode(initials)
    ))
}

/// PHP's `urlencode`: spaces become `+`, everything but letters, digits and `-_.` is %-encoded.
fn php_urlencode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (byte as char).to_string(),
            b' ' => "+".to_owned(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}
