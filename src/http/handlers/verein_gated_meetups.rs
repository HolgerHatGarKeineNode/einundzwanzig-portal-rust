use laravel::prelude::*;
use laravel::validation::Sometimes;
use serde::Serialize;
use serde_json::Value;

use crate::models::Meetup;
use crate::verein;

#[laravel::query]
pub struct GateOptions {
    leaders_only: Sometimes<Option<Value>>,
}

/// The PHP app's `VereinGatedMeetupController`: the meetups the association's site lists, with
/// the npubs of their association members.
pub async fn index(Query(options): Query<GateOptions>) -> laravel::Result<Json<Vec<GatedMeetup>>> {
    // `$request->boolean()`: `1`, `true`, `on` and `yes` count as true.
    let leaders_only = matches!(
        options.leaders_only.present().cloned().flatten(),
        Some(Value::String(flag)) if ["1", "true", "on", "yes"].contains(&flag.to_lowercase().as_str())
    );

    let meetups = verein::gated_meetups(leaders_only).await?;
    let mut gated = Vec::with_capacity(meetups.len());
    for meetup in &meetups {
        gated.push(GatedMeetup::new(meetup).await?);
    }

    Ok(Json(gated))
}

#[derive(Serialize)]
pub struct GatedMeetup {
    id: i64,
    slug: String,
    name: String,
    country_code: String,
    logo_url: String,
    member_npubs: Vec<String>,
}

impl GatedMeetup {
    async fn new(meetup: &Meetup) -> laravel::Result<Self> {
        // Blank rather than the placeholder when there is no logo.
        let logo_url = match &*meetup.logo {
            Some(logo) => logo.conversion_url_or_original("thumb").await?,
            None => String::new(),
        };
        let mut member_npubs: Vec<String> = Vec::new();
        for npub in meetup
            .users
            .iter()
            .filter_map(|user| crate::php::truthy(user.nostr.as_deref()))
        {
            if !member_npubs.iter().any(|known| known == npub) {
                member_npubs.push(npub.to_owned());
            }
        }

        Ok(Self {
            id: meetup.id,
            slug: meetup.slug.clone(),
            name: meetup.name.clone(),
            country_code: meetup.city.country.code.to_uppercase(),
            logo_url,
            member_npubs,
        })
    }
}
