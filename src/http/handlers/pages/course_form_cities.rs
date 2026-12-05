//! The course date form's "Stadt hinzufügen" flyout: `searchCity` asks OpenStreetMap for the town,
//! `useCity` makes a hit the date's city, found by name in its country or created with its OSM
//! reference.

use laravel::db;
use laravel::prelude::*;

use super::meetup_form_cities::{Found, chosen, found};
use crate::http::handlers::cities;
use crate::http::pages::existing_country;
use crate::http::requests::city::{from_place, search_settlements};
use crate::http::requests::{input, query_input};
use crate::models::{City, CityPolicy, User};

/// The query must be this long, as `newCityQuery`'s `min:2`; Nominatim is asked from three.
const MIN_QUERY: i64 = 2;

/// `searchCity`: the settlements for `newCityQuery` in `newCityCountryId`. `search()` is fail-soft
/// here, so an outage reads as no town.
pub async fn index(Authenticated(_): Authenticated<User>, request: Request) -> laravel::Result<Json<Found>> {
    existing_country(&request).await?;
    let (_, mut search) = search_settlements(&query_input(&request), MIN_QUERY).await?;
    search.failed = false;

    Ok(Json(found(search)))
}

/// `useCity($index)`: a hit the search did not return, a hit without a name, or a user who may not
/// create cities changes nothing.
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    existing_country(&request).await?;
    let input = input(&request);
    let (country, search) = search_settlements(&input, MIN_QUERY).await?;
    let Some(hit) = chosen(&input, &search).filter(|_| CityPolicy::create(&user)) else {
        return Ok(Redirect::back());
    };
    let name = crate::php::trim(hit.osm_name.as_deref().unwrap_or_default());
    if name.is_empty() {
        return Ok(Redirect::back());
    }

    let wanted = name.to_lowercase();
    let existing = City::query()
        .filter(City::country_id.eq(country.id))
        .filter(db::raw!("lower(name) = {wanted}"))
        .first()
        .await?;
    let city = match existing {
        Some(city) => city,
        None => cities::create(&from_place(name, country.id, hit), &user).await?,
    };

    Ok(Redirect::back().with("created_city_id", city.id))
}
