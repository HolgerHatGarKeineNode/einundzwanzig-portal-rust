//! The live Nostr profile (NIP-01 kind 0). The link-identity wizard offers its name and photo as
//! a source, and `FetchNostrProfileJob` copies them onto a user after a Nostr login.
//!
//! Unlike the PHP app, an event counts only when its id and signature check out, it is kind 0, and
//! its author is the key that was asked for: a relay can no longer hand one user another's profile.

use std::time::Duration;

use laravel::http::client::{self, StreamedResponse, reqwest};
use laravel::model::update;
use laravel::queue::{Queueable, job};
use laravel::storage;
use laravel::stream::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use nostr::event::{Event, Kind};
use nostr::filter::Filter;
use nostr::key::PublicKey;
use nostr::nips::nip19::FromBech32;

use crate::config::services::NostrConfig;
use crate::models::User;
use crate::nostr::event::npub;
use crate::nostr::relay;

/// The wizard renders while it waits, so the relays get less time than the queued job.
const WIZARD_TIMEOUT: Duration = Duration::from_secs(5);
const SYNC_TIMEOUT: Duration = Duration::from_secs(30);
/// No profile photo needs more; the PHP app stored whatever arrived within its timeout.
const MAX_PHOTO_BYTES: usize = 10 << 20;
/// The whole download, and each wait for more of it.
const PHOTO_TIMEOUT: Duration = Duration::from_secs(10);

/// `NostrProfilePhoto::IMAGE_TYPES`: the stored file's extension by content type.
const IMAGE_TYPES: [(&str, &str); 6] = [
    ("image/jpeg", "jpg"),
    ("image/jpg", "jpg"),
    ("image/png", "png"),
    ("image/gif", "gif"),
    ("image/webp", "webp"),
    ("image/avif", "avif"),
];

/// The fields `fetchNostrProfileMetadata` read from the kind-0 content.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NostrProfile {
    /// `display_name`, else `name`.
    pub name: Option<String>,
    pub about: Option<String>,
    pub picture: Option<String>,
    pub nip05: Option<String>,
    /// `lud16`, else `lud06`.
    pub lud16: Option<String>,
    pub website: Option<String>,
}

/// `fetchNostrProfileMetadata($npub)`: the profile from the first relay, in configured order, that
/// has one; `None` on any failure or timeout.
pub async fn fetch(npub: &str) -> laravel::Result<Option<NostrProfile>> {
    let Some(pubkey) = public_key(npub) else {
        tracing::warn!("Merge wizard: Nostr profile fetch failed: not an npub");
        return Ok(None);
    };
    let relays = laravel::config().section::<NostrConfig>().profile_relays();
    let filter = Filter::new().author(pubkey).kind(Kind::Metadata).limit(1);

    let answers = relay::query(&relays, &filter, WIZARD_TIMEOUT).await;

    Ok(answers
        .iter()
        .flatten()
        .filter(|event| is_profile_of(event, &[pubkey]))
        .find_map(|event| profile(&event.content)))
}

/// The PHP `json_decode($content, true)` that `is_array` accepted: an object, or a list whose
/// fields are then all missing.
fn profile(content: &str) -> Option<NostrProfile> {
    let empty = Map::new();
    let meta = match serde_json::from_str::<Value>(content).ok()? {
        Value::Object(meta) => meta,
        Value::Array(_) => empty,
        _ => return None,
    };
    let field = |names: &[&str]| coalesce(&meta, names);

    Some(NostrProfile {
        name: field(&["display_name", "name"]),
        about: field(&["about"]),
        picture: field(&["picture"]),
        nip05: field(&["nip05"]),
        lud16: field(&["lud16", "lud06"]),
        website: field(&["website"]),
    })
}

/// PHP's `$meta['a'] ?? $meta['b'] ?? null`: the first field that is set and not null, as PHP
/// would print it. An array or object stops the fallback and yields nothing.
fn coalesce(meta: &Map<String, Value>, names: &[&str]) -> Option<String> {
    let value = names
        .iter()
        .find_map(|name| meta.get(*name).filter(|value| !value.is_null()))?;

    php_scalar(value)
}

fn php_scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(if *flag { "1" } else { "" }.to_owned()),
        Value::Null | Value::Array(_) | Value::Object(_) => None,
    }
}

fn is_profile_of(event: &Event, pubkeys: &[PublicKey]) -> bool {
    event.kind == Kind::Metadata && pubkeys.contains(&event.pubkey)
}

/// swentel's `Key::convertToHex` for an `npub`; rust-nostr alone would take an `nprofile` too.
fn public_key(npub: &str) -> Option<PublicKey> {
    npub.starts_with("npub")
        .then(|| PublicKey::from_bech32(npub).ok())
        .flatten()
}

/// `NostrProfilePhoto::store($url)`: download an `http(s)` image whose host resolves only to public
/// addresses, without following redirects, and store it on the public disk. The stored path, or
/// `None` when it is refused or fails.
pub async fn store_photo(url: &str) -> laravel::Result<Option<String>> {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return Ok(refuse(url, "malformed url"));
    };
    if parsed.host_str().is_none_or(str::is_empty) {
        return Ok(refuse(url, "malformed url"));
    }
    if !matches!(parsed.scheme(), "http" | "https") {
        return Ok(refuse(url, "disallowed scheme"));
    }
    // The connection goes to exactly the addresses checked, so a second lookup can't swap in a
    // private one; the webhook delivery pins the same way.
    let Some((host, addresses)) = crate::changes::resolve_public_host(&parsed).await else {
        return Ok(refuse(url, "host does not resolve to a public IP"));
    };

    let response = client::get(url)
        .configure_transport(move |transport| {
            let transport = transport.redirect(reqwest::redirect::Policy::none());
            match &host {
                Some(host) => transport.resolve_to_addrs(host, &addresses),
                None => transport,
            }
        })
        .timeout(PHOTO_TIMEOUT)
        .stream()
        .await;
    let response = match response {
        Ok(response) => response,
        Err(error) => {
            tracing::error!(url, %error, "Failed to save Nostr profile photo");
            return Ok(None);
        }
    };

    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        return Ok(refuse(url, &format!("non-2xx response {status}")));
    }
    let content_type = response
        .header("content-type")
        .map(normalize_content_type)
        .unwrap_or_default();
    let Some(extension) = IMAGE_TYPES
        .iter()
        .find(|(mime, _)| *mime == content_type)
        .map(|(_, extension)| *extension)
    else {
        return Ok(refuse(url, "not an image content-type"));
    };
    let body = match tokio::time::timeout(PHOTO_TIMEOUT, read_capped(response, MAX_PHOTO_BYTES)).await {
        Ok(Ok(Some(body))) => body,
        Ok(Ok(None)) => return Ok(refuse(url, "larger than 10 MiB")),
        Ok(Err(error)) => {
            tracing::error!(url, %error, "Failed to save Nostr profile photo");
            return Ok(None);
        }
        Err(_) => {
            tracing::error!(
                url,
                "Failed to save Nostr profile photo: download took longer than 10 s"
            );
            return Ok(None);
        }
    };

    let path = format!("profile-photos/{}.{extension}", laravel::str::uuid());
    if let Err(error) = storage::disk("public")?.put(&path, body).await {
        tracing::error!(url, %error, "Failed to save Nostr profile photo");
        return Ok(None);
    }

    Ok(Some(path))
}

/// The body of `response`, or `None` once it is longer than `limit` bytes: a declared
/// `Content-Length` over the limit is refused unread, and a longer stream is dropped as soon as it
/// passes the limit, so no more than `limit` bytes plus one chunk are ever held.
pub async fn read_capped(response: StreamedResponse, limit: usize) -> Result<Option<Vec<u8>>, client::Error> {
    let declared = response
        .header("content-length")
        .and_then(|length| length.trim().parse::<u64>().ok());
    if declared.is_some_and(|length| length > limit as u64) {
        return Ok(None);
    }

    let mut body = Vec::new();
    let mut chunks = response.chunks();
    while let Some(chunk) = chunks.next().await {
        let chunk = chunk?;
        if body.len() + chunk.len() > limit {
            return Ok(None);
        }
        body.extend_from_slice(&chunk);
    }

    Ok(Some(body))
}

fn refuse(url: &str, reason: &str) -> Option<String> {
    tracing::warn!(url, reason, "Refused Nostr profile photo download");
    None
}

fn normalize_content_type(content_type: &str) -> String {
    content_type.split(';').next().unwrap_or_default().trim().to_lowercase()
}

/// The PHP app's `FetchNostrProfileJob`: copy the kind-0 name and photo onto one user after a
/// Nostr login, or onto every user with an npub.
#[derive(Queueable)]
pub struct FetchNostrProfile {
    pub user_id: Option<i64>,
}

impl FetchNostrProfile {
    pub fn for_user(user: &User) -> Self {
        Self { user_id: Some(user.id) }
    }

    pub fn for_everyone() -> Self {
        Self { user_id: None }
    }
}

#[job(name = "App\\Jobs\\FetchNostrProfileJob", timeout = 10.minutes())]
impl FetchNostrProfile {
    async fn handle(self) -> laravel::Result<()> {
        let users = match self.user_id {
            Some(id) => match User::find(id).await? {
                Some(user) if user.nostr.is_some() => vec![user],
                Some(user) => {
                    tracing::info!(user_id = user.id, "No nostr profile for user");
                    return Ok(());
                }
                None => return Ok(()),
            },
            None => {
                let users = User::query().filter(User::nostr.is_not_null()).get().await?;
                tracing::info!(count = users.len(), "Fetching nostr profiles for multiple users");
                users
            }
        };

        let mut authors: Vec<PublicKey> = Vec::new();
        for user in &users {
            let npub = crate::php::trim(user.nostr.as_deref().unwrap_or_default());
            // swentel threw on an npub that doesn't decode and failed the whole job; it is skipped.
            if let Some(pubkey) = npub.starts_with("npub1").then(|| public_key(npub)).flatten()
                && !authors.contains(&pubkey)
            {
                authors.push(pubkey);
            }
        }
        if authors.is_empty() {
            tracing::warn!("No valid nostr authors found");
            return Ok(());
        }

        let relays = laravel::config().section::<NostrConfig>().profile_sync_relays();
        let filter = Filter::new().authors(authors.iter().copied()).kind(Kind::Metadata);
        let answers = relay::query(&relays, &filter, SYNC_TIMEOUT).await;

        let mut updated = 0;
        for event in newest_per_author(answers.iter().flatten().filter(|event| is_profile_of(event, &authors))) {
            if apply(event).await? {
                updated += 1;
            }
        }
        tracing::info!(updated_count = updated, "Finished updating nostr profiles");

        Ok(())
    }
}

/// One profile per author, the newest; several relays may each answer with their copy.
fn newest_per_author<'a>(events: impl Iterator<Item = &'a Event>) -> Vec<&'a Event> {
    let mut newest: Vec<&Event> = Vec::new();
    for event in events {
        match newest.iter_mut().find(|kept| kept.pubkey == event.pubkey) {
            Some(kept) if kept.created_at < event.created_at => *kept = event,
            Some(_) => {}
            None => newest.push(event),
        }
    }

    newest
}

/// The job's per-message step: a profile with a `picture` updates the user of its npub, the name
/// first, then the photo. Whether a user was found.
async fn apply(event: &Event) -> laravel::Result<bool> {
    let profile = match serde_json::from_str::<Value>(&event.content) {
        Ok(Value::Object(profile)) => profile,
        Ok(_) => return Ok(false),
        Err(error) => {
            tracing::error!(pubkey = %event.pubkey, %error, "Failed to decode profile");
            return Ok(false);
        }
    };
    let Some(picture) = profile.get("picture").filter(|picture| !picture.is_null()) else {
        return Ok(false);
    };
    let npub = npub(&event.pubkey);
    let Some(mut user) = User::query().filter(User::nostr.eq(&npub)).first().await? else {
        return Ok(false);
    };

    // The PHP job took any set name, so a profile with `"name": ""` blanked the account's (P8).
    if let Some(name) = profile.get("name").and_then(php_scalar)
        && !name.trim().is_empty()
        && name != user.name
    {
        update!(user { name: name }).await?;
    }

    if let Value::String(url) = picture
        && let Some(path) = store_photo(url).await?
    {
        let previous = user.profile_photo_path.clone();
        update!(user {
            profile_photo_path: Some(path)
        })
        .await?;
        if let Some(previous) = previous
            && let Err(error) = storage::disk("public")?.delete(&previous).await
        {
            tracing::warn!(user_id = user.id, %error, "Could not delete the previous profile photo");
        }
        tracing::info!(user_id = user.id, "Profile photo updated from Nostr");
    }

    Ok(true)
}

#[cfg(test)]
mod tests {
    use nostr::key::Keys;
    use nostr::nips::nip19::{Nip19Profile, ToBech32};

    use super::*;

    #[test]
    fn only_an_npub_names_a_profile_author() {
        let author = Keys::generate().public_key();
        let nprofile = Nip19Profile::new(author, []).to_bech32().unwrap();

        assert_eq!(public_key(&npub(&author)), Some(author));
        assert_eq!(public_key(&nprofile), None);
        assert_eq!(public_key(&author.to_hex()), None);
    }

    #[test]
    fn the_profile_falls_back_only_where_php_s_null_coalescing_did() {
        let profile = profile(
            r#"{"display_name":null,"name":"satoshi","lud16":"","lud06":"lnurl1","about":true,"nip05":false,"website":1.5,"picture":["x"]}"#,
        )
        .unwrap();

        assert_eq!(profile.name.as_deref(), Some("satoshi"));
        assert_eq!(
            profile.lud16.as_deref(),
            Some(""),
            "an empty lud16 is set, so lud06 is not read"
        );
        assert_eq!(profile.about.as_deref(), Some("1"));
        assert_eq!(profile.nip05.as_deref(), Some(""));
        assert_eq!(profile.website.as_deref(), Some("1.5"));
        assert_eq!(profile.picture, None);
    }

    #[test]
    fn only_json_objects_and_lists_are_profiles() {
        assert_eq!(profile("[1,2]"), Some(NostrProfile::default()));
        for content in ["", "not json", "\"text\"", "42", "null"] {
            assert_eq!(profile(content), None, "{content}");
        }
    }
}
