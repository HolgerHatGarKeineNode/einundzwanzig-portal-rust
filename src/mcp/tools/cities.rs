//! `CreateCityTool`, `UpdateCityTool`, `ListMyCitiesTool` and `ShowMyCityTool`.

use serde_json::{Value, json};

use super::resolve::{self, Scope};
use super::{Args, Outcome, ToolError, error, present};
use crate::http::handlers::cities;
use crate::http::requests::city::{self as requests, Rules};
use crate::http::resources::CityResource;
use crate::models::{City, CityPolicy, User};

pub async fn create(mut args: Args, user: &User) -> Result<Outcome, ToolError> {
    if !CityPolicy::create(user) {
        return error("Nicht berechtigt, eine Stadt anzulegen.");
    }
    if let Some(message) = resolve::merge_foreign_key(
        &mut args,
        "country",
        "country_id",
        &Scope::all("countries"),
        "Land",
        true,
    )
    .await?
    {
        return error(message);
    }
    requests::normalise_store(&mut args);
    let fields = requests::validate(&args, Rules::ApiStore, None).await?;
    let (city, created) = cities::resolve_or_create(&fields, user).await?;

    let mut data = resource(city.id).await?;
    data["already_existed"] = Value::Bool(!created);

    super::json(data)
}

pub async fn update(mut args: Args, user: &User) -> Result<Outcome, ToolError> {
    let city = if present(args.get("id")) {
        match super::key(args.get("id"))? {
            Some(id) => City::find(id).await?,
            None => None,
        }
    } else {
        match resolve::global_by_name(&Scope::all("cities"), args.get("city"), "Städte").await? {
            Ok(id) => City::find(id).await?,
            Err(message) => return error(message),
        }
    };
    let Some(mut city) = city else {
        return error("Stadt nicht gefunden.");
    };
    if !CityPolicy::update(user, &city) {
        return error("Nur angemeldete Nutzer dürfen Städte bearbeiten.");
    }
    if let Some(message) = resolve::merge_foreign_key(
        &mut args,
        "country",
        "country_id",
        &Scope::all("countries"),
        "Land",
        false,
    )
    .await?
    {
        return error(message);
    }
    // The region within the requested country, or the city's own.
    if present(args.get("region")) && !present(args.get("region_id")) {
        let country_id = match args.get("country_id") {
            None | Some(Value::Null) => city.country_id,
            country => super::key(country)?.ok_or(ToolError::Internal)?,
        };
        let regions = Scope::where_column("regions", "country_id", country_id);
        if let Some(message) =
            resolve::merge_foreign_key(&mut args, "region", "region_id", &regions, "Region", false).await?
        {
            return error(message);
        }
    }

    // `UpdateCityRequest::forCity($city, ...)->rules()`, without the request's `messages()`.
    let fields = super::without_custom_messages(
        requests::validate(&args, Rules::ApiUpdate, Some(&city)).await,
        &[
            ("country_id", "Das angegebene Land existiert nicht.", "exists"),
            (
                "region_id",
                "Die angegebene Region gehoert nicht zu diesem Land.",
                "exists",
            ),
            ("name", "Eine Stadt mit diesem Namen existiert bereits.", "unique"),
        ],
    )
    .await?;
    let identity = requests::identity_changes(&city, &args);
    if !identity.is_empty() && !CityPolicy::update_identity(user, &city).await? {
        return error(format!(
            "Diese Felder darf nur der Ersteller, ein City-Steward oder ein Super-Admin ändern: {}. Die OSM-Referenz, Wikidata, Wikipedia und die Koordinaten kannst du dagegen frei pflegen.",
            identity.join(", ")
        ));
    }
    cities::save(&mut city, &fields, user).await?;

    super::json(resource(city.id).await?)
}

pub async fn list_mine(user: &User) -> Result<Outcome, ToolError> {
    if !CityPolicy::view_any(user) {
        return error("Nicht authentifiziert.");
    }
    let cities = City::query()
        .filter(City::created_by.eq(user.id))
        .order_by(City::name)
        .get()
        .await?;

    super::json(cities.iter().map(CityResource::new).collect::<Vec<_>>())
}

pub async fn show_mine(args: Args, user: &User) -> Result<Outcome, ToolError> {
    let id = match resolve::owned_by_name(&args, "cities", user, "Städte", "city").await? {
        Ok(id) => id,
        Err(message) => return error(message),
    };
    let city = City::find(id).await?.ok_or(ToolError::Internal)?;
    if !CityPolicy::view(user, &city).await? {
        return error("Nur der Ersteller oder ein Super-Admin darf diese Stadt sehen.");
    }

    super::json(CityResource::new(&city))
}

/// `CityResource::make($city->fresh())->resolve()` as a JSON object.
async fn resource(id: i64) -> Result<Value, ToolError> {
    let city = City::find(id).await?.ok_or(ToolError::Internal)?;

    Ok(json!(CityResource::new(&city)))
}
