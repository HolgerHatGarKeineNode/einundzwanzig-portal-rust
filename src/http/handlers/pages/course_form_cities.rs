//! The course date form's "Stadt hinzufügen" flyout (`useCity`): a place picked from the
//! OpenStreetMap search becomes the city of the date, found by name in its country or created.

use laravel::db;
use laravel::prelude::*;
use serde_json::Value;

use crate::changes::Action;
use crate::http::pages::existing_country;
use crate::http::requests::input;
use crate::models::{City, CityPolicy, Country, User};
use crate::php::validate;

/// `useCity`: a hit without a name, or a user who may not create cities, changes nothing.
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    existing_country(&request).await?;
    let input = input(&request);
    let name = input
        .get("osm_name")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default()
        .to_owned();
    let country = match validate::integer(input.get("newCityCountryId")) {
        Some(id) => Country::find(id).await?,
        None => None,
    };
    let (Some(country), false, true) = (country, name.is_empty(), CityPolicy::create(&user)) else {
        return Ok(Redirect::back());
    };

    let wanted = name.to_lowercase();
    let existing = City::query()
        .filter(City::country_id.eq(country.id))
        .filter(db::raw!("lower(name) = {wanted}"))
        .first()
        .await?;
    let city = match existing {
        Some(city) => city,
        None => {
            let city = City::create()
                .name(name)
                .country_id(country.id)
                .latitude(validate::number(input.get("osm_lat")).unwrap_or_default())
                .longitude(validate::number(input.get("osm_lon")).unwrap_or_default())
                .created_by(Some(user.id))
                .await?;
            crate::changes::city(&city, Action::Created, Some(user.id)).await?;
            city
        }
    };

    Ok(Redirect::back().with("created_city_id", city.id))
}
