use laravel::prelude::*;
use serde_json::{Value, json};

use super::lecturers::find;
use crate::http::requests::unauthorized;
use crate::http::resources::LecturerResource;
use crate::models::{Lecturer, LecturerPolicy, User};

/// `LecturerController::mine`: the lecturers the user added, by name.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    let lecturers = Lecturer::query()
        .with(Lecturer::media)
        .filter(Lecturer::created_by.eq(user.id))
        .order_by(Lecturer::name)
        .get()
        .await?;

    let mut data = Vec::with_capacity(lecturers.len());
    for lecturer in &lecturers {
        data.push(LecturerResource::new(lecturer).await?);
    }

    Ok(Json(json!({ "data": data })))
}

/// `LecturerController::mineShow`: only the creator or a super admin.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
) -> laravel::Result<Json<Value>> {
    let lecturer = find(&id).await?;
    if !LecturerPolicy::view(&user, &lecturer).await? {
        return Err(unauthorized());
    }

    Ok(Json(json!({ "data": LecturerResource::new(&lecturer).await? })))
}
