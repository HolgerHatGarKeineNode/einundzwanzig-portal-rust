//! The meetup forms' "Stadt hinzufügen" dialog (`createCity`): a city by name, country and
//! coordinates. Back on the form, the new city is the one chosen.

use laravel::prelude::*;
use serde_json::Value;

use crate::changes::Action;
use crate::http::pages::existing_country;
use crate::http::requests::input;
use crate::localization::{trans, trans_with};
use crate::models::{City, Country, User};
use crate::php::validate::{self, Rule, Validator};

/// `createCity` with the create form's rules. The edit form's copy lacked the coordinate range and
/// the "not both 0" check; both forms get them here.
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    existing_country(&request).await?;
    let input = input(&request);
    let name = input
        .get("newCityName")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let country_id = validate::integer(input.get("newCityCountryId"));
    let confirmed = match input.get("confirmDuplicateCity") {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::String(text)) => text == "1" || text == "true",
        _ => false,
    };

    let mut validator = Validator::new(&input)
        .attribute("newCityLatitude", trans("Breitengrad").await?)
        .attribute("newCityLongitude", trans("Längengrad").await?);
    use Rule::*;
    if validator.check("newCityName", &[Required, String, Max(255)]).await?
        && !confirmed
        && City::query()
            .filter(City::name.eq(name.clone()) & City::country_id.eq(country_id.unwrap_or_default()))
            .exists()
            .await?
    {
        let attribute = validate::attribute_name("newCityName").await?;
        validator.add(
            "newCityName",
            trans_with("validation.unique", &[("attribute", &attribute)]).await?,
        );
    }
    if validator.check("newCityCountryId", &[Required]).await?
        && !match country_id {
            Some(id) => Country::find(id).await?.is_some(),
            None => false,
        }
    {
        let attribute = validate::attribute_name("newCityCountryId").await?;
        validator.add(
            "newCityCountryId",
            trans_with("validation.exists", &[("attribute", &attribute)]).await?,
        );
    }
    validator
        .check("newCityLatitude", &[Required, Numeric, Between(-90, 90)])
        .await?;
    validator
        .check("newCityLongitude", &[Required, Numeric, Between(-180, 180)])
        .await?;
    validator.finish()?;

    let latitude = validate::number(input.get("newCityLatitude")).unwrap_or_default();
    let longitude = validate::number(input.get("newCityLongitude")).unwrap_or_default();
    if latitude == 0.0 && longitude == 0.0 {
        let mut zero = Validator::new(&input);
        zero.add(
            "newCityLatitude",
            trans("Breiten- und Längengrad dürfen nicht beide 0 sein.").await?,
        );
        zero.finish()?;
    }

    let city = City::create()
        .name(name)
        .country_id(country_id.unwrap_or_default())
        .latitude(latitude)
        .longitude(longitude)
        .created_by(Some(user.id))
        .await?;
    crate::changes::city(&city, Action::Created, Some(user.id)).await?;

    Ok(Redirect::back().with("created_city_id", city.id))
}
