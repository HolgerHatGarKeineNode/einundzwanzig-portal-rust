use laravel::prelude::*;
use serde_json::{Value, json};

use super::cities::find;
use crate::http::requests::unauthorized;
use crate::http::resources::CityResource;
use crate::models::{City, CityPolicy, User};

/// `CityController::mine`: the cities the user added, by name.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    let cities = City::query()
        .filter(City::created_by.eq(user.id))
        .order_by(City::name)
        .get()
        .await?;

    Ok(Json(
        json!({ "data": cities.iter().map(CityResource::new).collect::<Vec<_>>() }),
    ))
}

/// `CityController::mineShow`: only the creator or a super admin.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
) -> laravel::Result<Json<Value>> {
    let city = find(&id).await?;
    if !CityPolicy::view(&user, &city).await? {
        return Err(unauthorized());
    }

    Ok(Json(json!({ "data": CityResource::new(&city) })))
}
