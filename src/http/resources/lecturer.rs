use serde::Serialize;

use super::first_media_url;
use crate::models::Lecturer;
use crate::php;

/// The PHP app's `LecturerResource`, over a lecturer with its `media` loaded.
#[derive(Serialize)]
pub struct LecturerResource {
    id: i64,
    name: String,
    slug: String,
    subtitle: Option<String>,
    intro: Option<String>,
    description: Option<String>,
    active: bool,
    website: Option<String>,
    twitter_username: Option<String>,
    nostr: Option<String>,
    lightning_address: Option<String>,
    lnurl: Option<String>,
    node_id: Option<String>,
    paynym: Option<String>,
    /// `$this->team_id` of a table without that column: always `null`.
    team_id: Option<i64>,
    avatar: String,
    created_by: Option<i64>,
    created_at: Option<String>,
    created_at_iso: Option<String>,
    updated_at: Option<String>,
    updated_at_iso: Option<String>,
}

impl LecturerResource {
    pub async fn new(lecturer: &Lecturer) -> laravel::Result<Self> {
        Ok(Self {
            id: lecturer.id,
            name: lecturer.name.clone(),
            slug: lecturer.slug.clone(),
            subtitle: lecturer.subtitle.clone(),
            intro: lecturer.intro.clone(),
            description: lecturer.description.clone(),
            active: lecturer.active,
            website: lecturer.website.clone(),
            twitter_username: lecturer.twitter_username.clone(),
            nostr: lecturer.nostr.clone(),
            lightning_address: lecturer.lightning_address.clone(),
            lnurl: lecturer.lnurl.clone(),
            node_id: lecturer.node_id.clone(),
            paynym: lecturer.paynym.clone(),
            team_id: None,
            avatar: first_media_url(&lecturer.media, "avatar", "thumb").await?,
            created_by: lecturer.created_by,
            created_at: lecturer.created_at.as_ref().map(php::date::json),
            created_at_iso: lecturer.created_at.as_ref().map(php::date::iso8601),
            updated_at: lecturer.updated_at.as_ref().map(php::date::json),
            updated_at_iso: lecturer.updated_at.as_ref().map(php::date::iso8601),
        })
    }
}
