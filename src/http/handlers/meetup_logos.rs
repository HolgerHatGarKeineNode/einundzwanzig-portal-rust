use laravel::http::UploadedFile;
use laravel::model::MorphType;
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use super::meetups::{find, fresh_resource};
use crate::http::requests::unauthorized;
use crate::http::requests::upload;
use crate::models::{Meetup, MeetupPolicy, User};
use crate::php::validate::Validator;

/// The multipart body of an image upload; its rules run after authorization, as in a form request.
#[laravel::input]
#[validate(authenticated)]
pub struct ImageUpload {
    pub file: Option<UploadedFile>,
}

/// `MeetupController::uploadLogo`: the meetup's single logo, replaced.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Valid(upload): Valid<ImageUpload>,
) -> laravel::Result<Json<Value>> {
    let meetup = find(&id).await?;
    if !MeetupPolicy::update(&user, &meetup).await? {
        return Err(unauthorized());
    }
    let file = validated_image(upload).await?;
    crate::media::add(MorphType::of::<Meetup>(), meetup.id, "logo", &meetup.name, &file).await?;

    Ok(Json(json!({ "data": fresh_resource(meetup.id).await? })))
}

/// `UploadMediaRequest::rules`: the `file` field, required.
pub(crate) async fn validated_image(upload: ImageUpload) -> laravel::Result<UploadedFile> {
    let input = Map::new();
    let mut validator = Validator::new(&input);
    upload::validate(&mut validator, "file", upload.file.as_ref(), true).await?;
    validator.finish()?;

    upload.file.ok_or_else(|| laravel::abort(422))
}
