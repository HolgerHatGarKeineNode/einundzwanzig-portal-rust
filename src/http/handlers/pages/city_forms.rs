//! `cities.create` and `cities.edit`: a city with its OpenStreetMap place, coordinates and
//! population. Anyone signed in may enrich a city; on the edit page only its creator, a city
//! steward or a super admin may change the identity fields.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::http::handlers::cities;
use crate::http::pages::existing_country;
use crate::http::pages::seo::{self, SeoPage};
use crate::http::pages::{Seo, Visit, country_is};
use crate::http::requests::city::{self as requests, CityFields, IDENTITY_FIELDS, Rules};
use crate::http::requests::input;
use crate::http::requests::meetup_event::decimal;
use crate::http::url;
use crate::localization::trans;
use crate::models::{City, CityPolicy, Country, Region, User};
use crate::php::validate;

/// `osmFields()`: the columns a picked place fills.
const OSM_KEYS: [&str; 8] = [
    "osm_type",
    "osm_id",
    "osm_name",
    "osm_address",
    "osm_lat",
    "osm_lon",
    "wikidata",
    "wikipedia",
];

/// The form's fields, named as the PHP components' public properties.
#[derive(Serialize)]
struct FormValues {
    name: String,
    country_id: Option<String>,
    region_id: Option<String>,
    #[serde(rename = "osmPlace")]
    osm_place: Value,
    latitude: Option<f64>,
    longitude: Option<f64>,
    population: Option<i64>,
    population_date: Option<String>,
    #[serde(rename = "confirmDuplicate")]
    confirm_duplicate: bool,
}

/// What the edit page shows of the city besides its fields.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FormCity {
    id: i64,
    name: String,
    country_name: String,
    country_code: String,
    region_name: Option<String>,
}

/// `candidatesForName()`: one same-named place in the chosen country.
#[derive(Serialize)]
struct Candidate {
    id: i64,
    region: Option<String>,
    latitude: f64,
    longitude: f64,
}

/// `cities.create`: the country of the URL preselected.
pub async fn create(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Page> {
    let country = existing_country(&request).await?;
    if !CityPolicy::create(&user) {
        return Err(laravel::abort(403));
    }
    let country_id = Country::query()
        .filter(country_is(&country))
        .first()
        .await?
        .map(|country| country.id.to_string());
    let form = FormValues {
        name: String::new(),
        country_id,
        region_id: None,
        osm_place: json!({}),
        latitude: None,
        longitude: None,
        population: None,
        population_date: None,
        confirm_duplicate: false,
    };
    let submit = url::to(&format!("{country}/cities"));

    render(&request, seo::CITIES_CREATE, None, form, true, submit).await
}

/// `createCity`: a failed save lists the same-named places of the chosen country back.
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let country = existing_country(&request).await?;
    let input = form_input(&request);
    let candidates = candidates(&input).await?;
    let fields = match requests::validate(&input, Rules::Form, None).await {
        Ok(fields) => fields,
        Err(error) => {
            request.session()?.flash("duplicateCandidates", &candidates);
            return Err(error);
        }
    };

    let city = cities::create(&with_osm(fields, &input), &user).await?;

    Ok(Redirect::to(index_url(&city, &country).await?).with("status", trans("City successfully created!").await?))
}

/// `cities.edit`: every signed-in user may enrich a city.
pub async fn edit(Authenticated(user): Authenticated<User>, city: City, request: Request) -> laravel::Result<Page> {
    let country = existing_country(&request).await?;
    if !CityPolicy::update(&user, &city) {
        return Err(laravel::abort(403));
    }
    let can_edit_identity = CityPolicy::update_identity(&user, &city).await?;
    let osm_place = match city.osm_id {
        Some(osm_id) => json!({
            "osm_type": &city.osm_type,
            "osm_id": osm_id,
            "osm_name": &city.osm_name,
            "osm_address": &city.osm_address,
            "osm_lat": city.osm_lat.as_ref().map(ToString::to_string),
            "osm_lon": city.osm_lon.as_ref().map(ToString::to_string),
            "wikidata": &city.wikidata,
            "wikipedia": &city.wikipedia,
        }),
        None => json!({}),
    };
    let form = FormValues {
        name: city.name.clone(),
        country_id: Some(city.country_id.to_string()),
        region_id: city.region_id.map(|id| id.to_string()),
        osm_place,
        latitude: Some(city.latitude),
        longitude: Some(city.longitude),
        population: city.population,
        population_date: city.population_date.clone(),
        confirm_duplicate: false,
    };
    let submit = url::to(&format!("{country}/cities/{}", city.id));

    render(&request, seo::CITIES_EDIT, Some(&city), form, can_edit_identity, submit).await
}

/// `updateCity`: an identity change without the right is the PHP component's `403`.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut city: City,
    request: Request,
) -> laravel::Result<Redirect> {
    let country = existing_country(&request).await?;
    let mut input = form_input(&request);
    take_picked_coordinates(&mut input);
    // The component compares all five properties, so a field the request leaves out is `null`.
    let identity: Map<String, Value> = IDENTITY_FIELDS
        .into_iter()
        .map(|field| (field.to_owned(), input.get(field).cloned().unwrap_or(Value::Null)))
        .collect();
    if !requests::identity_changes(&city, &identity).is_empty() && !CityPolicy::update_identity(&user, &city).await? {
        return Err(laravel::abort_with(
            403,
            trans("Only the person who added this city, a city steward or an admin can change these fields.").await?,
        ));
    }
    let fields = requests::validate(&input, Rules::Form, Some(&city)).await?;
    cities::save(&mut city, &with_osm(fields, &input), &user).await?;

    Ok(Redirect::to(index_url(&city, &country).await?).with("status", trans("City successfully updated!").await?))
}

/// a77ffed: a picked place is the only source of the edit form's coordinates; without one the city
/// keeps those it has.
fn take_picked_coordinates(input: &mut Map<String, Value>) {
    let Some(place) = input
        .get("osmPlace")
        .filter(|place| place.get("osm_id").is_some_and(|id| !id.is_null()))
    else {
        return;
    };
    let picked = [("latitude", "osm_lat"), ("longitude", "osm_lon")]
        .map(|(field, key)| (field, validate::number(place.get(key))));
    for (field, value) in picked {
        if let Some(value) = value {
            input.insert(field.to_owned(), value.into());
        }
    }
}

/// The form's fields with the name trimmed before the unique rule sees it.
fn form_input(request: &Request) -> Map<String, Value> {
    let mut input = input(request);
    if let Some(Value::String(name)) = input.get_mut("name") {
        *name = crate::php::trim(name).to_owned();
    }
    input
}

/// `osmFields()`: all eight OSM columns of the picked place, the empty ones too, so that removing
/// the place clears them.
fn with_osm(mut fields: CityFields, input: &Map<String, Value>) -> CityFields {
    let place = input.get("osmPlace").and_then(Value::as_object);
    let value = |key: &str| place.and_then(|place| place.get(key)).filter(|value| !value.is_null());
    let text = |key: &str| Some(value(key).and_then(Value::as_str).map(str::to_owned));
    fields.osm_type = text(OSM_KEYS[0]);
    fields.osm_id = Some(validate::integer(value(OSM_KEYS[1])));
    fields.osm_name = text(OSM_KEYS[2]);
    fields.osm_address = text(OSM_KEYS[3]);
    fields.osm_lat = Some(value(OSM_KEYS[4]).and_then(decimal));
    fields.osm_lon = Some(value(OSM_KEYS[5]).and_then(decimal));
    fields.wikidata = text(OSM_KEYS[6]);
    fields.wikipedia = text(OSM_KEYS[7]);
    fields
}

/// `candidatesForName()`: the same-named places in the chosen country.
async fn candidates(input: &Map<String, Value>) -> laravel::Result<Vec<Candidate>> {
    let name = input.get("name").and_then(Value::as_str).unwrap_or_default();
    let country_id = validate::integer(input.get("country_id"));
    let (false, Some(country_id)) = (name.is_empty(), country_id) else {
        return Ok(Vec::new());
    };

    let mut found = Vec::new();
    for city in cities::matching_name(name, Some(country_id)).await? {
        found.push(Candidate {
            region: cities::region_code(&city).await?,
            id: city.id,
            latitude: city.latitude,
            longitude: city.longitude,
        });
    }

    Ok(found)
}

/// `route_with_country('cities.index', ['country' => $this->pickerCountryCode ?? $this->country])`:
/// the list of the country the city now belongs to.
async fn index_url(city: &City, country: &str) -> laravel::Result<String> {
    let code = Country::find(city.country_id)
        .await?
        .map_or_else(|| country.to_owned(), |country| country.code);

    Ok(url::to(&format!("{code}/cities")))
}

async fn render(
    request: &Request,
    page: SeoPage,
    city: Option<&City>,
    form: FormValues,
    can_edit_identity: bool,
    submit: String,
) -> laravel::Result<Page> {
    let visit = Visit::of(request).await?;
    let countries: Vec<Value> = Country::query()
        .order_by(Country::name)
        .get()
        .await?
        .into_iter()
        .map(|country| json!({ "id": country.id, "name": country.name, "code": country.code }))
        .collect();
    let regions: Vec<Value> = Region::query()
        .order_by(Region::name)
        .get()
        .await?
        .into_iter()
        .map(|region| json!({ "id": region.id, "countryId": region.country_id, "name": region.name }))
        .collect();
    let city = match city {
        Some(city) => {
            let country = Country::find(city.country_id).await?;
            let region = match city.region_id {
                Some(id) => Region::find(id).await?.map(|region| region.name),
                None => None,
            };
            Some(FormCity {
                id: city.id,
                name: city.name.clone(),
                country_name: country.as_ref().map(|country| country.name.clone()).unwrap_or_default(),
                country_code: country.map(|country| country.code.to_lowercase()).unwrap_or_default(),
                region_name: region,
            })
        }
        None => None,
    };
    let candidates = request
        .session()?
        .get::<Value>("duplicateCandidates")
        .unwrap_or_else(|| json!([]));

    Ok(inertia::render(
        "Cities/Form",
        props! {
            seo => Seo::new(&visit, page).await?,
            city => city,
            form => form,
            countries => countries,
            regions => regions,
            canEditIdentity => can_edit_identity,
            duplicateCandidates => candidates,
            urls => json!({ "submit": submit, "index": url::to(&format!("{}/cities", visit.country)) }),
        },
    ))
}
