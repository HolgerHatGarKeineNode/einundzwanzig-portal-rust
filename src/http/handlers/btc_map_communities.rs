use laravel::prelude::*;
use serde::Serialize;
use serde_json::Value;

use crate::models::{City, Meetup};
use crate::php;

/// The PHP app's `BtcMapCommunityController`: the EINUNDZWANZIG meetups for BTC Map's community
/// layer. In production only meetups whose city has an outline and a population take part.
pub async fn index() -> laravel::Result<Response> {
    let production = laravel::config().app.env.is_production();

    // No ORDER BY, as in PHP.
    let meetups = Meetup::query()
        .with((
            Meetup::city.with(City::country),
            Meetup::logo,
            Meetup::original_slug_redirect,
        ))
        .filter(Meetup::community.eq("einundzwanzig"))
        .when(production, |query| {
            query.has_where(
                Meetup::city,
                !City::simplified_geojson.is_null() & !City::population.is_null() & !City::population_date.is_null(),
            )
        })
        .get()
        .await?;

    let communities: Vec<Community> = meetups.iter().map(Community::new).collect();

    Ok(Json(communities).with_headers([("content-type", "application/json;charset=UTF-8"), ("charset", "utf-8")]))
}

#[derive(Serialize)]
struct Community {
    id: String,
    tags: CommunityTags,
}

#[derive(Serialize)]
struct CommunityTags {
    #[serde(rename = "type")]
    kind: &'static str,
    name: String,
    continent: &'static str,
    #[serde(rename = "icon:square")]
    icon_square: String,
    #[serde(rename = "contact:twitter")]
    twitter: Option<String>,
    #[serde(rename = "contact:website")]
    website: Option<String>,
    #[serde(rename = "contact:telegram")]
    telegram: Option<String>,
    #[serde(rename = "contact:nostr")]
    nostr: Option<String>,
    organization: &'static str,
    language: String,
    geo_json: Option<Value>,
    population: Option<i64>,
    #[serde(rename = "population:date")]
    population_date: Option<String>,
}

impl Community {
    fn new(meetup: &Meetup) -> Self {
        let city = &*meetup.city;

        Self {
            // BTC Map keys its communities by this id; a renamed slug would read as a new one.
            id: meetup.stable_slug().to_owned(),
            tags: CommunityTags {
                kind: "community",
                name: meetup.name.clone(),
                continent: "europe",
                icon_square: meetup.logo_square_url(),
                twitter: php::truthy(meetup.twitter_username.as_deref())
                    .map(|username| format!("https://twitter.com/{username}")),
                website: meetup.webpage.clone(),
                telegram: meetup.telegram_link.clone(),
                nostr: meetup.nostr.clone(),
                organization: "einundzwanzig",
                language: city
                    .country
                    .language_codes
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "de".to_owned()),
                geo_json: city.simplified_geojson.as_ref().map(php::json::round_trip),
                population: city.population,
                population_date: city.population_date.clone(),
            },
        }
    }
}
