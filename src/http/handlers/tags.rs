//! The tag picker's `createTag`, the only write the picker has.

use laravel::prelude::*;
use serde_json::Value;

use crate::models::User;
use crate::php::validate::{Rule, Validator};
use crate::tags::{self, PickerOption};

/// The typed tag, created or found; `null` when the name is too short or too long, as the PHP
/// action returned without a word.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    request: Request,
) -> laravel::Result<Json<Option<PickerOption>>> {
    let input = crate::http::requests::input(&request);
    let mut validator = Validator::new(&input);
    validator
        .check("type", &[Rule::Required, Rule::In(&tags::TYPES)])
        .await?;
    validator.finish()?;

    let name = input.get("name").and_then(Value::as_str).unwrap_or_default();
    let kind = input.get("type").and_then(Value::as_str).unwrap_or_default();

    Ok(Json(tags::create(name, kind, &user).await?))
}
