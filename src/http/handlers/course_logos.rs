use laravel::model::MorphType;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::courses::{find, fresh_resource};
use super::meetup_logos::{ImageUpload, validated_image};
use crate::http::requests::unauthorized;
use crate::models::{Course, CoursePolicy, User};

/// `CourseController::uploadLogo`: the course's single logo, replaced.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Valid(upload): Valid<ImageUpload>,
) -> laravel::Result<Json<Value>> {
    let course = find(&id).await?;
    if !CoursePolicy::update(&user, &course).await? {
        return Err(unauthorized());
    }
    let file = validated_image(upload).await?;
    crate::media::add(MorphType::of::<Course>(), course.id, "logo", &course.name, &file).await?;

    Ok(Json(json!({ "data": fresh_resource(course.id).await? })))
}
