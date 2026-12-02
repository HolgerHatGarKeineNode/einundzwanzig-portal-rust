use laravel::prelude::*;

use crate::models::User;

/// The PHP app's `NostrPlebController`: every distinct npub a user entered, newest user first.
pub async fn index() -> laravel::Result<Json<Vec<String>>> {
    let users = User::query()
        .filter(User::nostr.starts_with("npub1"))
        .order_by(User::id.desc())
        .get()
        .await?;

    let mut npubs: Vec<String> = Vec::new();
    // PHP's `LIKE 'npub1%'` is case-sensitive on PostgreSQL.
    for npub in users
        .into_iter()
        .filter_map(|user| user.nostr)
        .filter(|npub| npub.starts_with("npub1"))
    {
        if !npubs.contains(&npub) {
            npubs.push(npub);
        }
    }

    Ok(Json(npubs))
}
