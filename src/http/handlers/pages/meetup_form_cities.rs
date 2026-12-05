//! The meetup forms' "Stadt hinzufügen" dialog (issue #148): `searchCity` asks OpenStreetMap for the
//! town, `chooseCity` makes a hit the form's city. Organisers no longer type coordinates.

use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::http::handlers::cities;
use crate::http::pages::existing_country;
use crate::http::requests::city::{from_place, search_settlements};
use crate::http::requests::{input, query_input};
use crate::localization::trans;
use crate::models::{City, CityPolicy, User};
use crate::osm::{Place, Search};
use crate::php::validate::{self, Validator};

/// The query must be this long, as `newCityQuery`'s `min:3`.
const MIN_QUERY: i64 = 3;

/// One `newCityResults` row as the dialog lists it.
#[derive(Serialize)]
pub struct Hit {
    osm_type: String,
    osm_id: i64,
    osm_name: Option<String>,
    osm_address: Option<String>,
}

#[derive(Serialize)]
pub struct Found {
    results: Vec<Hit>,
    /// `newCityFailed`: OpenStreetMap could not be asked, which is not the same as no town.
    failed: bool,
}

/// A same-named city in the country, as the confirmation lists it.
#[derive(Serialize)]
struct Duplicate {
    id: i64,
    latitude: f64,
    longitude: f64,
}

/// `searchCity`: the settlements for `newCityQuery` in `newCityCountryId`.
pub async fn index(Authenticated(_): Authenticated<User>, request: Request) -> laravel::Result<Json<Found>> {
    existing_country(&request).await?;
    let (_, search) = search_settlements(&query_input(&request), MIN_QUERY).await?;

    Ok(Json(found(search)))
}

/// The hit at the posted `index` of the search; `None` for an index the search did not list.
pub(super) fn chosen<'a>(input: &Map<String, Value>, search: &'a Search) -> Option<&'a Place> {
    let index = usize::try_from(validate::integer(input.get("index"))?).ok()?;
    search.places.get(index)
}

pub(super) fn found(search: Search) -> Found {
    let results = search
        .places
        .into_iter()
        .map(|place| Hit {
            osm_type: place.osm_type,
            osm_id: place.osm_id,
            osm_name: place.osm_name,
            osm_address: place.osm_address,
        })
        .collect();

    Found {
        results,
        failed: search.failed,
    }
}

/// `chooseCity($index)`: the city with the hit's OSM reference is chosen; a name the country already
/// has waits for `confirmDuplicateCity`; otherwise the hit becomes a new city. Back on the form, the
/// city is the one chosen.
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    existing_country(&request).await?;
    let input = input(&request);
    let (country, search) = search_settlements(&input, MIN_QUERY).await?;
    let Some(hit) = chosen(&input, &search) else {
        return Ok(Redirect::back());
    };
    if !CityPolicy::create(&user) {
        let mut validator = Validator::new(&input);
        validator.add("newCityQuery", trans("Du darfst keine Stadt anlegen.").await?);
        validator.finish()?;
    }
    let name = crate::php::trim(hit.osm_name.as_deref().unwrap_or_default());
    if name.is_empty() {
        return Ok(Redirect::back());
    }

    let same_place = City::query()
        .filter(City::osm_type.eq(hit.osm_type.clone()) & City::osm_id.eq(hit.osm_id))
        .first()
        .await?;
    if let Some(city) = same_place {
        return Ok(Redirect::back().with("created_city_id", city.id));
    }

    let confirmed = matches!(input.get("confirmDuplicateCity"), Some(Value::Bool(true)))
        || input.get("confirmDuplicateCity").and_then(Value::as_str) == Some("1");
    let duplicates: Vec<Duplicate> = cities::matching_name(name, Some(country.id))
        .await?
        .into_iter()
        .map(|city| Duplicate {
            id: city.id,
            latitude: city.latitude,
            longitude: city.longitude,
        })
        .collect();
    if !duplicates.is_empty() && !confirmed {
        return Ok(Redirect::back().with("city_duplicates", duplicates));
    }
    if hit.osm_lat.is_none() || hit.osm_lon.is_none() {
        return Ok(Redirect::back());
    }

    let city = cities::create(&from_place(name, country.id, hit), &user).await?;

    Ok(Redirect::back().with("created_city_id", city.id))
}
