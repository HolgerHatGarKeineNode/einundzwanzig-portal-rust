use laravel::model::MorphType;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::lecturers::{find, fresh_resource};
use super::meetup_logos::{ImageUpload, validated_image};
use crate::http::requests::unauthorized;
use crate::models::{Lecturer, LecturerPolicy, User};

/// `LecturerController::uploadAvatar`: the lecturer's single avatar, replaced.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Valid(upload): Valid<ImageUpload>,
) -> laravel::Result<Json<Value>> {
    let lecturer = find(&id).await?;
    if !LecturerPolicy::update(&user, &lecturer).await? {
        return Err(unauthorized());
    }
    let file = validated_image(upload).await?;
    crate::media::add(
        MorphType::of::<Lecturer>(),
        lecturer.id,
        "avatar",
        &lecturer.name,
        &file,
    )
    .await?;

    Ok(Json(json!({ "data": fresh_resource(lecturer.id).await? })))
}
