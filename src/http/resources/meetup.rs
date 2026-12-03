use serde::Serialize;

use crate::models::Meetup;
use crate::php;

/// The PHP app's `MeetupResource`.
#[derive(Serialize)]
pub struct MeetupResource {
    id: i64,
    name: String,
    slug: String,
    city_id: i64,
    intro: Option<String>,
    telegram_link: Option<String>,
    webpage: Option<String>,
    twitter_username: Option<String>,
    matrix_group: Option<String>,
    nostr: Option<String>,
    simplex: Option<String>,
    signal: Option<String>,
    community: Option<String>,
    visible_on_map: bool,
    is_active: bool,
    rsvp_enabled: bool,
    attendees_public: bool,
    nostr_publishing_enabled: bool,
    /// `whenPivotLoaded('meetup_user')`: only in lists read through the user's meetups.
    #[serde(skip_serializing_if = "Option::is_none")]
    is_leader: Option<bool>,
    logo: String,
    last_event_at: Option<String>,
    last_event_at_iso: Option<String>,
    created_by: Option<i64>,
    created_at: Option<String>,
    created_at_iso: Option<String>,
    updated_at: Option<String>,
    updated_at_iso: Option<String>,
}

impl MeetupResource {
    /// The meetup with its `logo` loaded.
    pub async fn new(meetup: &Meetup) -> laravel::Result<Self> {
        let logo = match &*meetup.logo {
            Some(logo) => logo.conversion_url_or_original("thumb").await?,
            None => meetup.logo_url().await?,
        };

        Ok(Self {
            id: meetup.id,
            name: meetup.name.clone(),
            slug: meetup.slug.clone(),
            city_id: meetup.city_id,
            intro: meetup.intro.clone(),
            telegram_link: meetup.telegram_link.clone(),
            webpage: meetup.webpage.clone(),
            twitter_username: meetup.twitter_username.clone(),
            matrix_group: meetup.matrix_group.clone(),
            nostr: meetup.nostr.clone(),
            simplex: meetup.simplex.clone(),
            signal: meetup.signal.clone(),
            community: meetup.community.clone(),
            visible_on_map: meetup.visible_on_map,
            is_active: meetup.is_active,
            rsvp_enabled: meetup.rsvp_enabled,
            attendees_public: meetup.attendees_public,
            nostr_publishing_enabled: meetup.nostr_publishing_enabled,
            is_leader: None,
            logo,
            last_event_at: meetup.last_event_at.as_ref().map(php::date::json),
            last_event_at_iso: meetup.last_event_at.as_ref().map(php::date::iso8601),
            created_by: meetup.created_by,
            created_at: meetup.created_at.as_ref().map(php::date::json),
            created_at_iso: meetup.created_at.as_ref().map(php::date::iso8601),
            updated_at: meetup.updated_at.as_ref().map(php::date::json),
            updated_at_iso: meetup.updated_at.as_ref().map(php::date::iso8601),
        })
    }

    /// The meetup as listed through the user's `meetup_user` row.
    pub async fn with_pivot(meetup: &Meetup, is_leader: bool) -> laravel::Result<Self> {
        Ok(Self {
            is_leader: Some(is_leader),
            ..Self::new(meetup).await?
        })
    }
}
