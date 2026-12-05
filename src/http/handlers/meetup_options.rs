//! `MeetupController::index` on `GET /api/meetup`: the meetup picker's options, the signed-in
//! user's meetups. The PHP route sat outside `auth:sanctum`, so it refused every caller with a 401.

use laravel::prelude::*;
use laravel::validation::Sometimes;
use serde_json::{Value, json};

use crate::mcp::records;
use crate::models::{City, Meetup, User};
use crate::php;

#[laravel::query]
pub struct MeetupFilters {
    search: Option<String>,
    selected: Sometimes<Option<Value>>,
}

/// The user's meetups by name, ten without `selected`, each as Eloquent serializes the selected
/// columns with the appended `profile_image` and the eager-loaded `city.country`.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<MeetupFilters>,
) -> laravel::Result<Json<Vec<Value>>> {
    let like = php::truthy(filters.search.as_deref()).map(|search| format!("%{search}%"));
    let selected = filters
        .selected
        .present()
        .map(|selected| php::numeric_ids(selected.as_ref()));

    let meetups = Meetup::query()
        .has_where(Meetup::users, User::id.eq(user.id))
        .with(Meetup::logo)
        .order_by(Meetup::name)
        // Grouped: the PHP query's ungrouped `orWhereHas` let in other users' meetups by city name.
        .when_some(like, |query, like| {
            query.filter(Meetup::name.like(like.clone()) | Meetup::city.exists_where(City::name.like(like)))
        })
        .when(selected.is_none(), |query| query.limit(10))
        .when_some(selected, |query, ids| query.filter(Meetup::id.is_in(ids)))
        .get()
        .await?;

    let mut options = Vec::with_capacity(meetups.len());
    for meetup in &meetups {
        options.push(option(meetup).await?);
    }

    Ok(Json(options))
}

async fn option(meetup: &Meetup) -> laravel::Result<Value> {
    let profile_image = match &*meetup.logo {
        Some(logo) => logo.conversion_url_or_original("thumb").await?,
        None => meetup.logo_url().await?,
    };

    Ok(json!({
        "id": meetup.id,
        "name": meetup.name,
        "city_id": meetup.city_id,
        "slug": meetup.slug,
        "profile_image": profile_image,
        "city": city_with_country(meetup.city_id).await?,
    }))
}

/// `$meetup->city` with its `country`, both `toArray()`ed with every column.
async fn city_with_country(city_id: i64) -> laravel::Result<Value> {
    let Value::Object(mut city) = records::fresh("city", city_id).await? else {
        return Ok(Value::Null);
    };
    let country = match city.get("country_id").and_then(Value::as_i64) {
        Some(country_id) => records::fresh("country", country_id).await?,
        None => Value::Null,
    };
    city.insert("country".to_owned(), country);

    Ok(Value::Object(city))
}
