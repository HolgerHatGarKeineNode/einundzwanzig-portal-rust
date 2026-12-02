use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Meetup, User};

/// The PHP app's `PublicMeetupLeaderController`: the well-formed npubs of each map meetup's leaders.
pub async fn index() -> laravel::Result<Json<Vec<MeetupLeaders>>> {
    let meetups = Meetup::query()
        .filter(Meetup::visible_on_map.eq(true))
        .with(Meetup::leaders.query(|users| users.filter(!User::nostr.is_null())))
        .order_by(Meetup::id)
        .get()
        .await?;

    Ok(Json(
        meetups
            .iter()
            .map(|meetup| {
                let mut npubs: Vec<String> = Vec::new();
                for npub in meetup.leaders.iter().filter_map(|user| user.nostr.as_deref()) {
                    let npub = crate::php::trim(npub);
                    if is_well_formed_npub(npub) && !npubs.iter().any(|known| known == npub) {
                        npubs.push(npub.to_owned());
                    }
                }
                MeetupLeaders {
                    meetup_id: meetup.id,
                    npubs,
                }
            })
            .filter(|row| !row.npubs.is_empty())
            .collect(),
    ))
}

/// `^npub1[bech32 charset]{58}$`.
fn is_well_formed_npub(npub: &str) -> bool {
    const CHARSET: &[u8] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";

    npub.strip_prefix("npub1")
        .is_some_and(|data| data.len() == 58 && data.bytes().all(|byte| CHARSET.contains(&byte)))
}

#[derive(Serialize)]
pub struct MeetupLeaders {
    meetup_id: i64,
    npubs: Vec<String>,
}
