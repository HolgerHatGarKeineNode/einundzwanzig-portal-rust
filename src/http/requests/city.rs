//! The PHP app's `StoreCityRequest` and `UpdateCityRequest`, the rules of the `cities.create` and
//! `cities.edit` Livewire forms, and `City::identityChanges`.

use laravel::numeric::Decimal;
use serde_json::{Map, Value};

use super::meetup_event::decimal;
use crate::localization::{trans, trans_with};
use crate::models::{City, Country, Region};
use crate::osm::{self, Place};
use crate::php::validate::{self, Rule, Validator};

const OSM_TYPES: &[&str] = &["node", "way", "relation"];

/// `City::IDENTITY_FIELDS`: what only the creator, a city steward or a super admin may change.
pub const IDENTITY_FIELDS: [&str; 5] = ["name", "country_id", "region_id", "population", "population_date"];

/// Which of the three rule sets a write runs.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Rules {
    /// `StoreCityRequest`.
    ApiStore,
    /// `UpdateCityRequest`: every rule behind `sometimes` but the OSM pair's.
    ApiUpdate,
    /// `cities.create::createCity` and `cities.edit::updateCity`.
    Form,
}

/// The columns a write sets: each `Some` when the validated input has the field.
#[derive(Clone, Default)]
pub struct CityFields {
    pub name: Option<String>,
    pub country_id: Option<i64>,
    pub region_id: Option<Option<i64>>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub population: Option<Option<i64>>,
    pub population_date: Option<Option<String>>,
    pub osm_type: Option<Option<String>>,
    pub osm_id: Option<Option<i64>>,
    pub osm_name: Option<Option<String>>,
    pub osm_address: Option<Option<String>>,
    pub osm_lat: Option<Option<Decimal>>,
    pub osm_lon: Option<Option<Decimal>>,
    pub wikidata: Option<Option<String>>,
    pub wikipedia: Option<Option<String>>,
    /// Never a column: `Arr::except($validated, ['confirm_duplicate'])`.
    pub confirm_duplicate: bool,
}

/// Sets each column of `CityFields` that the request has on a create or update builder.
macro_rules! set_city_fields {
    ($builder:expr, $fields:expr) => {{
        let fields: &$crate::http::requests::city::CityFields = $fields;
        let mut builder = $builder;
        set_city_fields!(@each builder, fields, name, country_id, region_id, latitude, longitude, population,
            population_date, osm_type, osm_id, osm_name, osm_address, osm_lat, osm_lon, wikidata, wikipedia);
        builder
    }};
    (@each $builder:ident, $fields:ident, $($column:ident),+) => {
        $(if let Some(value) = $fields.$column.clone() {
            $builder = $builder.$column(value);
        })+
    };
}
pub(crate) use set_city_fields;

/// `StoreCityRequest::normalise`: the coordinates fall back to the OSM point, the name is trimmed.
pub fn normalise_store(input: &mut Map<String, Value>) {
    for (field, fallback) in [("latitude", "osm_lat"), ("longitude", "osm_lon")] {
        let value = match input.get(field) {
            Some(value) if !value.is_null() => value.clone(),
            _ => input.get(fallback).cloned().unwrap_or(Value::Null),
        };
        input.insert(field.to_owned(), value);
    }
    if let Some(Value::String(name)) = input.get_mut("name") {
        *name = crate::php::trim(name).to_owned();
    }
}

/// The rules of `rules`, in their order. `city` is the city under edit: the unique name rule
/// ignores it, and its country stands in for a `country_id` the request leaves out.
pub async fn validate(input: &Map<String, Value>, rules: Rules, city: Option<&City>) -> laravel::Result<CityFields> {
    use Rule::*;

    let api = rules != Rules::Form;
    let partial: &[Rule] = if rules == Rules::ApiUpdate { &[Sometimes] } else { &[] };
    let with = |list: &[Rule<'static>]| [partial, list].concat();
    let mut validator = Validator::new(input);
    // a77ffed: the create form takes its coordinates from the OpenStreetMap pick only.
    let pick_required = rules == Rules::Form && city.is_none();
    let no_pick = trans("Wähle einen Ort auf OpenStreetMap. Die Koordinaten setzen wir daraus.").await?;
    if pick_required {
        validator = validator
            .message("osmPlace.osm_id.required", no_pick.clone())
            .attribute("osmPlace.osm_id", trans("OpenStreetMap").await?);
    } else if !api {
        validator = validator
            .attribute("latitude", trans("Breitengrad").await?)
            .attribute("longitude", trans("Längengrad").await?);
    }
    let country_message = if api {
        Some(trans("Das angegebene Land existiert nicht.").await?)
    } else {
        None
    };
    let region_message = if api {
        Some(trans("Die angegebene Region gehoert nicht zu diesem Land.").await?)
    } else {
        None
    };
    let country_id = match input.get("country_id") {
        Some(value) => validate::integer(Some(value)),
        None => city.map(|city| city.country_id),
    };
    // The form's checkbox is the component's `bool $confirmDuplicate`.
    let confirmed = boolean(input.get(if api { "confirm_duplicate" } else { "confirmDuplicate" }));
    let country_rules: &[Rule] = if api { &[Required, Integer] } else { &[Required] };

    if rules == Rules::Form {
        check_name(&mut validator, input, rules, city, country_id, confirmed).await?;
        validator.check("country_id", country_rules).await?;
        country_exists(&mut validator, input, false, None).await?;
    } else {
        validator.check("country_id", &with(country_rules)).await?;
        country_exists(&mut validator, input, true, country_message).await?;
        check_name(&mut validator, input, rules, city, country_id, confirmed).await?;
    }
    match rules {
        Rules::ApiStore => {
            validator
                .check("longitude", &[RequiredWithout("osm_lon"), Numeric])
                .await?;
            validator
                .check("latitude", &[RequiredWithout("osm_lat"), Numeric])
                .await?;
        }
        Rules::ApiUpdate => {
            validator.check("confirm_duplicate", &[Sometimes, Boolean]).await?;
        }
        Rules::Form => {}
    }
    validator.check("region_id", &with(&[Nullable, Integer])).await?;
    region_exists(&mut validator, input, country_id, region_message).await?;
    match rules {
        Rules::ApiUpdate => {
            validator.check("longitude", &[Sometimes, Required, Numeric]).await?;
            validator.check("latitude", &[Sometimes, Required, Numeric]).await?;
        }
        Rules::Form if pick_required => {
            validator.check("osmPlace.osm_id", &[Required]).await?;
        }
        Rules::Form => {
            validator
                .check("latitude", &[Required, Numeric, Between(-90, 90)])
                .await?;
            validator
                .check("longitude", &[Required, Numeric, Between(-180, 180)])
                .await?;
        }
        Rules::ApiStore => {}
    }
    validator
        .check("population", &with(&[Nullable, Integer, Min(0)]))
        .await?;
    validator
        .check("population_date", &with(&[Nullable, String, Max(255)]))
        .await?;
    if rules == Rules::ApiStore {
        validator.check("confirm_duplicate", &[Sometimes, Boolean]).await?;
    }
    if api {
        validator
            .check("osm_type", &[Nullable, RequiredWith("osm_id"), In(OSM_TYPES)])
            .await?;
        validator
            .check("osm_id", &[Nullable, RequiredWith("osm_type"), Integer, Min(1)])
            .await?;
        validator
            .check("osm_name", &with(&[Nullable, String, Max(255)]))
            .await?;
        validator
            .check("osm_address", &with(&[Nullable, String, Max(255)]))
            .await?;
        validator
            .check("osm_lat", &with(&[Nullable, Numeric, Between(-90, 90)]))
            .await?;
        validator
            .check("osm_lon", &with(&[Nullable, Numeric, Between(-180, 180)]))
            .await?;
        validator.check("wikidata", &with(&[Nullable, String, Max(32)])).await?;
        validator
            .check("wikipedia", &with(&[Nullable, String, Max(255)]))
            .await?;
    }
    validator.finish()?;

    let (latitude, longitude) = if pick_required {
        let picked = |key: &str| validate::number(input.get("osmPlace").and_then(|place| place.get(key)));
        let (Some(latitude), Some(longitude)) = (picked("osm_lat"), picked("osm_lon")) else {
            let mut unplaced = Validator::new(input);
            unplaced.add("osmPlace.osm_id", no_pick);
            return Err(unplaced.finish().expect_err("an error was added"));
        };
        (Some(latitude), Some(longitude))
    } else {
        (
            validate::number(input.get("latitude")),
            validate::number(input.get("longitude")),
        )
    };
    if rules == Rules::Form && latitude == Some(0.0) && longitude == Some(0.0) {
        let mut zero = Validator::new(input);
        zero.add(
            "osmPlace.osm_id",
            trans("Breiten- und Längengrad dürfen nicht beide 0 sein.").await?,
        );
        zero.finish()?;
    }

    Ok(fields(input, rules, country_id, latitude, longitude, confirmed))
}

/// The validated input as column values: `validated()` holds only the fields the rules name and
/// the request has; the form's are always all there.
fn fields(
    input: &Map<String, Value>,
    rules: Rules,
    country_id: Option<i64>,
    latitude: Option<f64>,
    longitude: Option<f64>,
    confirmed: bool,
) -> CityFields {
    let has = |key: &str| rules == Rules::Form || input.contains_key(key);
    let text = |key: &str| has(key).then(|| input.get(key).and_then(Value::as_str).map(str::to_owned));
    let osm = |key: &str| (rules != Rules::Form && input.contains_key(key)).then(|| input.get(key));

    CityFields {
        name: input.get("name").and_then(Value::as_str).map(str::to_owned),
        country_id: if has("country_id") { country_id } else { None },
        region_id: has("region_id").then(|| validate::integer(input.get("region_id"))),
        latitude: if has("latitude") { latitude } else { None },
        longitude: if has("longitude") { longitude } else { None },
        population: has("population").then(|| validate::integer(input.get("population"))),
        population_date: text("population_date"),
        osm_type: osm("osm_type").map(|value| value.and_then(Value::as_str).map(str::to_owned)),
        osm_id: osm("osm_id").map(validate::integer),
        osm_name: osm("osm_name").map(|value| value.and_then(Value::as_str).map(str::to_owned)),
        osm_address: osm("osm_address").map(|value| value.and_then(Value::as_str).map(str::to_owned)),
        osm_lat: osm("osm_lat").map(|value| value.and_then(decimal)),
        osm_lon: osm("osm_lon").map(|value| value.and_then(decimal)),
        wikidata: osm("wikidata").map(|value| value.and_then(Value::as_str).map(str::to_owned)),
        wikipedia: osm("wikipedia").map(|value| value.and_then(Value::as_str).map(str::to_owned)),
        confirm_duplicate: confirmed,
    }
}

/// `required|string|max:255`, and but for the API's store the name unique in its country unless
/// the duplicate is confirmed. The store leaves same-named places to `City::resolveOrCreate`.
async fn check_name(
    validator: &mut Validator<'_>,
    input: &Map<String, Value>,
    rules: Rules,
    city: Option<&City>,
    country_id: Option<i64>,
    confirmed: bool,
) -> laravel::Result<()> {
    use Rule::*;

    let list: &[Rule] = if rules == Rules::ApiUpdate {
        &[Sometimes, Required, String, Max(255)]
    } else {
        &[Required, String, Max(255)]
    };
    validator.check("name", list).await?;
    let Some(Value::String(name)) = input.get("name") else {
        return Ok(());
    };
    let Some(country_id) = country_id.filter(|_| rules != Rules::ApiStore && !confirmed) else {
        return Ok(());
    };
    let ignored = city.map(|city| city.id);
    let taken = City::query()
        .filter(City::name.eq(name.clone()) & City::country_id.eq(country_id))
        .when(ignored.is_some(), |query| {
            query.filter(City::id.ne(ignored.unwrap_or_default()))
        })
        .exists()
        .await?;
    if taken {
        let message = if rules == Rules::ApiUpdate {
            trans("Eine Stadt mit diesem Namen existiert bereits.").await?
        } else {
            let attribute = validate::attribute_name("name").await?;
            trans_with("validation.unique", &[("attribute", &attribute)]).await?
        };
        validator.add("name", message);
    }

    Ok(())
}

/// `exists:countries,id`. A key that isn't a whole number makes Postgres fail the query, which the
/// PHP app answers with a `500`; the API's `integer` rule has reported it already, the form fails
/// the rule.
async fn country_exists(
    validator: &mut Validator<'_>,
    input: &Map<String, Value>,
    api: bool,
    message: Option<String>,
) -> laravel::Result<()> {
    let value = input.get("country_id");
    if value.is_none_or(Value::is_null) {
        return Ok(());
    }
    let found = match validate::integer(value) {
        Some(id) => Country::find(id).await?.is_some(),
        None => api,
    };
    if !found {
        add_exists(validator, "country_id", message).await?;
    }

    Ok(())
}

/// `Rule::exists('regions', 'id')->where('country_id', $countryId)`.
async fn region_exists(
    validator: &mut Validator<'_>,
    input: &Map<String, Value>,
    country_id: Option<i64>,
    message: Option<String>,
) -> laravel::Result<()> {
    let value = input.get("region_id");
    if value.is_none_or(Value::is_null) {
        return Ok(());
    }
    let found = match (validate::integer(value), country_id) {
        (Some(id), Some(country_id)) => {
            Region::query()
                .filter(Region::id.eq(id) & Region::country_id.eq(country_id))
                .exists()
                .await?
        }
        (None, _) => true,
        (Some(_), None) => false,
    };
    if !found {
        add_exists(validator, "region_id", message).await?;
    }

    Ok(())
}

async fn add_exists(validator: &mut Validator<'_>, field: &str, message: Option<String>) -> laravel::Result<()> {
    let message = match message {
        Some(message) => message,
        None => {
            let attribute = validate::attribute_name(field).await?;
            trans_with("validation.exists", &[("attribute", &attribute)]).await?
        }
    };
    validator.add(field, message);

    Ok(())
}

/// PHP's `filter_var($value, FILTER_VALIDATE_BOOLEAN)`.
pub fn boolean(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_f64() == Some(1.0),
        Some(Value::String(text)) => matches!(
            crate::php::trim(text).to_lowercase().as_str(),
            "1" | "true" | "on" | "yes"
        ),
        _ => false,
    }
}

/// `City::identityChanges($input)`: the identity fields the input changes. `null` against a value
/// is a change, anything that is not a scalar always is, the rest compares as PHP's `(string)`
/// casts do, so `"42"` from a form and `42` from JSON are the same.
pub fn identity_changes(city: &City, input: &Map<String, Value>) -> Vec<&'static str> {
    IDENTITY_FIELDS
        .into_iter()
        .filter(|field| {
            let Some(new) = input.get(*field) else {
                return false;
            };
            let old = match *field {
                "name" => Some(city.name.clone()),
                "country_id" => Some(city.country_id.to_string()),
                "region_id" => city.region_id.map(|id| id.to_string()),
                "population" => city.population.map(|count| count.to_string()),
                _ => city.population_date.clone(),
            };
            match (new, old) {
                (Value::Null, old) => old.is_some(),
                (_, None) => true,
                (Value::Array(_) | Value::Object(_), _) => true,
                (new, Some(old)) => php_string(new) != old,
            }
        })
        .collect()
}

/// The city dialogs' `searchCity()`: `newCityCountryId` `required|exists:countries,id` and
/// `newCityQuery` `required|string|min:<min>`, then OpenStreetMap's settlements for the query in
/// that country. A pick searches again (from the cache) instead of taking a hit from the browser,
/// as the PHP components kept their results `#[Locked]`.
pub async fn search_settlements(input: &Map<String, Value>, min: i64) -> laravel::Result<(Country, osm::Search)> {
    use Rule::*;

    let mut validator = Validator::new(input);
    let country = match validate::integer(input.get("newCityCountryId")) {
        Some(id) => Country::find(id).await?,
        None => None,
    };
    if validator.check("newCityCountryId", &[Required]).await? && country.is_none() {
        let attribute = validate::attribute_name("newCityCountryId").await?;
        validator.add(
            "newCityCountryId",
            trans_with("validation.exists", &[("attribute", &attribute)]).await?,
        );
    }
    validator.check("newCityQuery", &[Required, String, Min(min)]).await?;
    validator.finish()?;

    let country = country.expect("validated above");
    let query = input.get("newCityQuery").and_then(Value::as_str).unwrap_or_default();
    let search = osm::settlements(query, Some(&country.code)).await?;

    Ok((country, search))
}

/// A city made from an OpenStreetMap hit: its name, position and every OSM column it brings.
pub fn from_place(name: &str, country_id: i64, place: &Place) -> CityFields {
    let coordinate = |value: Option<f64>| Some(value.and_then(|value| decimal(&Value::from(value))));

    CityFields {
        name: Some(name.to_owned()),
        country_id: Some(country_id),
        latitude: place.osm_lat,
        longitude: place.osm_lon,
        population: Some(place.population),
        osm_type: Some(Some(place.osm_type.clone())),
        osm_id: Some(Some(place.osm_id)),
        osm_name: Some(place.osm_name.clone()),
        osm_address: Some(place.osm_address.clone()),
        osm_lat: coordinate(place.osm_lat),
        osm_lon: coordinate(place.osm_lon),
        wikidata: Some(place.wikidata.clone()),
        wikipedia: Some(place.wikipedia.clone()),
        ..CityFields::default()
    }
}

/// PHP's `(string)` cast of a scalar.
fn php_string(value: &Value) -> String {
    match value {
        Value::Bool(true) => "1".to_owned(),
        Value::Bool(false) | Value::Null => String::new(),
        Value::Number(number) => match (number.as_i64(), number.as_f64()) {
            (Some(int), _) => int.to_string(),
            (None, Some(float)) if float.fract() == 0.0 && float.abs() < 1e15 => format!("{float:.0}"),
            (None, Some(float)) => float.to_string(),
            _ => number.to_string(),
        },
        Value::String(text) => text.clone(),
        Value::Array(_) | Value::Object(_) => String::new(),
    }
}
