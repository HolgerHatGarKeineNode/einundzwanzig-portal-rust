use laravel::db;
use laravel::prelude::*;
use laravel::validation::Sometimes;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::changes::Action;
use crate::http::requests::city::{self as requests, CityFields, Rules, set_city_fields};
use crate::http::requests::{input, unauthorized};
use crate::http::resources::CityResource;
use crate::localization::trans_with;
use crate::models::{City, CityPolicy, Region, User};
use crate::php;
use crate::php::validate::Validator;

/// How many same-named places a `422` of `City::resolveOrCreate` lists.
const LISTED_CANDIDATES: usize = 10;

/// The query of `CityController::index`, read as PHP reads it: a blank `withDetails` or
/// `selected` still counts as sent, and `selected` may be one id or a list.
#[laravel::query]
pub struct CityFilters {
    search: Option<String>,
    #[serde(rename = "withDetails")]
    with_details: Sometimes<Option<Value>>,
    selected: Sometimes<Option<Value>>,
}

/// The city picker's options, shaped exactly as the PHP app's `CityController::index`.
pub async fn index(Query(filters): Query<CityFilters>) -> laravel::Result<Json<Vec<CityOption>>> {
    let with_details = !filters.with_details.is_missing();
    // PHP's truthiness: a blank search and "0" both mean no search.
    let search = filters.search.filter(|search| search != "0");
    let selected = filters
        .selected
        .present()
        .map(|selected| php::numeric_ids(selected.as_ref()));
    let limited = selected.is_none() && !with_details;

    let cities = City::query()
        .with(City::country)
        .order_by(City::name)
        // PHP's `whereLike` doesn't escape `%` or `_` in the search either.
        .when_some(search, |query, search| {
            query.filter(City::name.like(format!("%{search}%")))
        })
        .when_some(selected, |query, ids| query.filter(City::id.is_in(ids)))
        .when(limited, |query| query.limit(10))
        .get()
        .await?;

    Ok(Json(
        cities
            .into_iter()
            .map(|city| CityOption::new(city, with_details))
            .collect(),
    ))
}

#[derive(Serialize)]
pub struct CityOption {
    id: i64,
    name: String,
    country_id: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    flag: Option<String>,
    country: CountryOption,
}

#[derive(Serialize)]
pub struct CountryOption {
    id: i64,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<String>,
}

impl CityOption {
    fn new(city: City, with_details: bool) -> Self {
        let country = &*city.country;

        Self {
            id: city.id,
            country_id: city.country_id,
            flag: with_details
                .then(|| crate::http::url::to(&format!("vendor/blade-flags/country-{}.svg", country.code))),
            country: CountryOption {
                id: country.id,
                name: country.name.clone(),
                code: with_details.then(|| country.code.clone()),
            },
            name: city.name,
        }
    }
}

/// `CityController::store`: the one city the input names (`200`), or a new one (`201`).
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    let mut input = input(&request);
    if !CityPolicy::create(&user) {
        return Err(unauthorized());
    }
    requests::normalise_store(&mut input);
    let fields = requests::validate(&input, Rules::ApiStore, None).await?;
    let (city, created) = resolve_or_create(&fields, &user).await?;

    Ok(Json(json!({ "data": fresh_resource(city.id).await? }))
        .into_response()
        .with_status(if created { 201 } else { 200 }))
}

/// `CityController::update`: anyone signed in enriches a city; changing an identity field needs
/// the creator, a city steward or a super admin, judged on the raw input before the rules run.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let mut city = find(&id).await?;
    let input = input(&request);
    let identity = !requests::identity_changes(&city, &input).is_empty();
    if !CityPolicy::update(&user, &city) || (identity && !CityPolicy::update_identity(&user, &city).await?) {
        return Err(unauthorized());
    }
    let fields = requests::validate(&input, Rules::ApiUpdate, Some(&city)).await?;
    save(&mut city, &fields, &user).await?;

    Ok(Json(json!({ "data": fresh_resource(city.id).await? })))
}

/// `City::create($validated)` as the user, with the change recorded.
pub(crate) async fn create(fields: &CityFields, user: &User) -> laravel::Result<City> {
    let builder = City::create()
        .name(fields.name.clone().unwrap_or_default())
        .country_id(fields.country_id.unwrap_or_default())
        .latitude(fields.latitude.unwrap_or_default())
        .longitude(fields.longitude.unwrap_or_default())
        .created_by(Some(user.id));
    let city = set_city_fields!(builder, fields).await?;
    crate::changes::city(&city, Action::Created, Some(user.id)).await?;

    Ok(city)
}

/// `$city->update($validated)`, recorded when anything changed.
pub(crate) async fn save(city: &mut City, fields: &CityFields, user: &User) -> laravel::Result<()> {
    let before = city.updated_at;
    set_city_fields!(city.update(), fields).await?;
    if city.updated_at != before {
        crate::changes::city(city, Action::Updated, Some(user.id)).await?;
    }

    Ok(())
}

/// Implicit route binding by id, as the PHP app answers it: Postgres rejects a key that isn't a
/// number (`500`), and a missing row carries Laravel's `ModelNotFoundException` message.
pub(crate) async fn find(id: &str) -> laravel::Result<City> {
    let Ok(key) = id.parse::<i64>() else {
        return Err(laravel::abort(500));
    };

    City::find(key)
        .await?
        .ok_or_else(|| crate::http::model_not_found("City", key))
}

/// `City::matchingName`: the name compared trimmed and case-insensitively, in id order.
pub(crate) async fn matching_name(name: &str, country_id: Option<i64>) -> laravel::Result<Vec<City>> {
    let wanted = php::trim(name).to_lowercase();

    City::query()
        .filter(db::raw!("lower(trim(name)) = {wanted}"))
        .when_some(country_id, |query, id| query.filter(City::country_id.eq(id)))
        .order_by(City::id)
        .get()
        .await
}

/// `CityResource::make($city->fresh())`.
async fn fresh_resource(id: i64) -> laravel::Result<CityResource> {
    let city = City::find(id)
        .await?
        .ok_or_else(|| crate::http::model_not_found("City", id))?;

    Ok(CityResource::new(&city))
}

/// `City::resolveOrCreate`: an OSM reference finds its city or creates it, and so does a confirmed
/// duplicate. Otherwise exactly one same-named city in the country is the answer, several are a
/// `422`, and a name that exists in another country needs the reference or the confirmation.
pub(crate) async fn resolve_or_create(fields: &CityFields, user: &User) -> laravel::Result<(City, bool)> {
    let name = php::trim(fields.name.as_deref().unwrap_or_default()).to_owned();
    let osm_type = fields
        .osm_type
        .clone()
        .flatten()
        .filter(|value| !php::trim(value).is_empty());
    if let (Some(osm_type), Some(osm_id)) = (osm_type, fields.osm_id.flatten()) {
        let existing = City::query()
            .filter(City::osm_type.eq(osm_type) & City::osm_id.eq(osm_id))
            .first()
            .await?;
        return match existing {
            Some(city) => Ok((city, false)),
            None => Ok((create(fields, user).await?, true)),
        };
    }
    if fields.confirm_duplicate {
        return Ok((create(fields, user).await?, true));
    }

    let mut candidates = matching_name(&name, fields.country_id).await?;
    if candidates.len() == 1 {
        return Ok((candidates.remove(0), false));
    }
    if candidates.len() > 1 {
        let count = candidates.len().to_string();
        let list = describe(&candidates).await?;
        return Err(name_error(
            trans_with(
                ":name ist in diesem Land mehrdeutig — :count Orte tragen den Namen. Waehle einen davon ueber seine id, oder schicke osm_type und osm_id mit, um eindeutig zu sein. Kandidaten: :list",
                &[("name", &name), ("count", &count), ("list", &list)],
            )
            .await?,
        ));
    }
    let elsewhere = matching_name(&name, None).await?;
    if !elsewhere.is_empty() {
        let list = describe(&elsewhere).await?;
        return Err(name_error(
            trans_with(
                "Es gibt bereits mindestens einen Ort namens :name. Das ist kein Widerspruch — gleichnamige Orte existieren wirklich. Schicke osm_type und osm_id mit, um diesen Ort eindeutig zu machen, oder setze confirm_duplicate, wenn es bewusst ein weiterer Ort gleichen Namens sein soll. Vorhanden: :list",
                &[("name", &name), ("list", &list)],
            )
            .await?,
        ));
    }

    Ok((create(fields, user).await?, true))
}

/// `ValidationException::withMessages(['name' => $message])`.
fn name_error(message: String) -> laravel::Error {
    let empty = Map::new();
    let mut validator = Validator::new(&empty);
    validator.add("name", message);
    validator.finish().err().unwrap_or_else(|| laravel::abort(422))
}

/// `describeCandidates`: at most ten `disambiguationLabel`s, `#id REGION lat/lon`.
async fn describe(cities: &[City]) -> laravel::Result<String> {
    let mut labels = Vec::new();
    for city in cities.iter().take(LISTED_CANDIDATES) {
        labels.push(disambiguation_label(city).await?);
    }

    Ok(labels.join("; "))
}

/// `City::disambiguationLabel`: `#id`, the region code if any, and the point to four decimals.
pub(crate) async fn disambiguation_label(city: &City) -> laravel::Result<String> {
    let mut parts = vec![format!("#{}", city.id)];
    if let Some(region) = region_code(city).await? {
        parts.push(region);
    }
    parts.push(format!(
        "{}/{}",
        four_decimals(city.latitude),
        four_decimals(city.longitude)
    ));

    Ok(parts.join(" "))
}

/// `number_format($value, 4)` of a coordinate, which never reaches a thousands separator. PHP 8
/// never returns `-0`, so a value that rounds to zero loses its sign.
fn four_decimals(value: f64) -> String {
    let formatted = format!("{value:.4}");
    match formatted.strip_prefix('-') {
        Some(unsigned) if unsigned.chars().all(|c| c == '0' || c == '.') => unsigned.to_owned(),
        _ => formatted,
    }
}

/// `mb_strtoupper($city->region->code)`, when the city has a region with a code.
pub(crate) async fn region_code(city: &City) -> laravel::Result<Option<String>> {
    let Some(region_id) = city.region_id else {
        return Ok(None);
    };

    Ok(Region::find(region_id)
        .await?
        .map(|region| region.code.to_uppercase())
        .filter(|code| !code.is_empty()))
}
