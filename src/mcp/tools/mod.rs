//! The 34 tools of `EinundzwanzigServer`, each the port of one `App\Mcp\Tools` class. A tool
//! answers with JSON or with an error text; validation errors and failures become error texts the
//! way `CallTool` turns their exceptions into them.

mod cities;
mod course_events;
mod courses;
mod event_tags;
mod lecturers;
mod meetup_events;
mod meetups;
mod resolve;
mod search;
mod super_admin;

use std::sync::LazyLock;

pub use resolve::rows;

use laravel::validation::InvalidInput;
use serde_json::{Map, Value};

use crate::http::resources::MediaResource;
use crate::models::{Media, User};

pub type Args = Map<String, Value>;

/// What a tool answers: `Response::json($data)` or `Response::error($message)`.
pub type Outcome = Result<Value, String>;

/// An exception inside a tool: a PHP `TypeError` or `ErrorException` on loosely typed input, or a
/// failure of the code the tool calls, such as a validation error.
#[derive(Debug)]
pub enum ToolError {
    Internal,
    Failed(laravel::Error),
}

impl From<laravel::Error> for ToolError {
    fn from(error: laravel::Error) -> Self {
        Self::Failed(error)
    }
}

/// `tools/list` as the PHP app serves it: its `toArray()` of every tool, in registration order.
static DEFINITIONS: LazyLock<Vec<Value>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../tools.json")).expect("tools.json is the PHP app's valid tools/list")
});

/// `shouldRegister`: the `super-admin-*` tools exist only for super admins.
fn registered(name: &str, super_admin: bool) -> bool {
    super_admin || !name.starts_with("super-admin-")
}

fn name_of(definition: &Value) -> &str {
    definition.get("name").and_then(Value::as_str).unwrap_or_default()
}

/// The definitions of the tools the user may call.
pub async fn visible(user: &User) -> laravel::Result<Vec<Value>> {
    let super_admin = user.has_role("super-admin").await?;

    Ok(DEFINITIONS
        .iter()
        .filter(|definition| registered(name_of(definition), super_admin))
        .cloned()
        .collect())
}

/// The registered tool of that exact name.
pub async fn find(name: &str, user: &User) -> laravel::Result<Option<&'static str>> {
    let super_admin = user.has_role("super-admin").await?;

    Ok(DEFINITIONS
        .iter()
        .map(name_of)
        .find(|candidate| *candidate == name && registered(candidate, super_admin)))
}

/// The tool's result text and whether it is an error.
pub async fn call(name: &str, args: Args, user: &User) -> (String, bool) {
    match run(name, args, user).await {
        Ok(Ok(data)) => (crate::php::json::encode(&data), false),
        Ok(Err(message)) => (message, true),
        Err(error) => (exception_text(error), true),
    }
}

async fn run(name: &str, args: Args, user: &User) -> Result<Outcome, ToolError> {
    match name {
        "create-meetup-tool" => meetups::create(args, user).await,
        "update-meetup-tool" => meetups::update(args, user).await,
        "add-meetup-to-mine-tool" => meetups::add_to_mine(args, user).await,
        "list-my-meetups-tool" => meetups::list_mine(user).await,
        "show-my-meetup-tool" => meetups::show_mine(args, user).await,
        "create-meetup-event-tool" => meetup_events::create(args, user).await,
        "update-meetup-event-tool" => meetup_events::update(args, user).await,
        "list-my-meetup-events-tool" => meetup_events::list_mine(user).await,
        "show-my-meetup-event-tool" => meetup_events::show_mine(args, user).await,
        "create-city-tool" => cities::create(args, user).await,
        "update-city-tool" => cities::update(args, user).await,
        "list-my-cities-tool" => cities::list_mine(user).await,
        "show-my-city-tool" => cities::show_mine(args, user).await,
        "create-lecturer-tool" => lecturers::create(args, user).await,
        "update-lecturer-tool" => lecturers::update(args, user).await,
        "list-my-lecturers-tool" => lecturers::list_mine(user).await,
        "show-my-lecturer-tool" => lecturers::show_mine(args, user).await,
        "create-course-tool" => courses::create(args, user).await,
        "update-course-tool" => courses::update(args, user).await,
        "list-my-course-events-tool" => course_events::list_mine(args, user).await,
        "create-course-event-tool" => course_events::create(args, user).await,
        "update-course-event-tool" => course_events::update(args, user).await,
        "search-meetups-tool" => search::meetups(args).await,
        "search-cities-tool" => search::cities(args).await,
        "search-lecturers-tool" => search::lecturers(args).await,
        "search-courses-tool" => search::courses(args).await,
        "list-countries-tool" => search::countries(args).await,
        "list-event-tags-tool" => search::event_tags().await,
        "super-admin-list-models-tool" => super_admin::list_models(user).await,
        "super-admin-describe-model-tool" => super_admin::describe_model(args, user).await,
        "super-admin-list-records-tool" => super_admin::list_records(args, user).await,
        "super-admin-show-record-tool" => super_admin::show_record(args, user).await,
        "super-admin-create-record-tool" => super_admin::create_record(args, user).await,
        "super-admin-update-record-tool" => super_admin::update_record(args, user).await,
        _ => Err(ToolError::Internal),
    }
}

/// `CallTool`'s catch blocks: a validation error lists all its messages, anything else is hidden
/// behind one sentence and reported.
fn exception_text(error: ToolError) -> String {
    const INTERNAL: &str = "An internal server error occurred.";

    let ToolError::Failed(error) = error else {
        return INTERNAL.to_owned();
    };
    if let Some(invalid) = error.downcast_ref::<InvalidInput>() {
        let messages: Vec<&str> = invalid.errors().values().flatten().map(String::as_str).collect();
        return if messages.is_empty() {
            "The given data was invalid.".to_owned()
        } else {
            messages.join(" ")
        };
    }
    tracing::error!(error = %error, "MCP tool failed");

    INTERNAL.to_owned()
}

/// `ResolvesEntities::present`: neither `null` nor `""`.
pub fn present(value: Option<&Value>) -> bool {
    value.is_some_and(|value| !value.is_null() && value.as_str() != Some(""))
}

/// A scalar coerced to a PHP string; an array is an exception.
pub fn text(value: &Value) -> Result<String, ToolError> {
    super::protocol::php_string(value).ok_or(ToolError::Internal)
}

/// The key of `Model::find($value)` / `whereKey($value)` as PDO binds it against a `bigint`
/// column: `null` finds nothing, an integer or a string Postgres reads as one is the key, `true`
/// binds as `"1"`, and anything else makes Postgres fail the query.
pub fn key(value: Option<&Value>) -> Result<Option<i64>, ToolError> {
    let text = match value {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::Number(number)) if number.is_i64() => return Ok(number.as_i64()),
        Some(Value::Array(_) | Value::Object(_)) => return Err(ToolError::Internal),
        Some(value) => text(value)?,
    };
    let trimmed = text.trim_matches(|character: char| character.is_ascii_whitespace());
    let digits = trimmed.strip_prefix(['+', '-']).unwrap_or(trimmed);
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(ToolError::Internal);
    }

    trimmed
        .strip_prefix('+')
        .unwrap_or(trimmed)
        .parse::<i64>()
        .map(Some)
        .map_err(|_| ToolError::Internal)
}

/// `Response::json($data)`.
pub fn json(value: impl serde::Serialize) -> Result<Outcome, ToolError> {
    Ok(Ok(serde_json::to_value(value).map_err(laravel::Error::from)?))
}

/// A loaded `media` relation as `toArray()` serializes it.
pub async fn media_array(media: &[Media]) -> laravel::Result<Value> {
    serde_json::to_value(MediaResource::collection(media).await?).map_err(laravel::Error::from)
}

/// `Response::error($message)`.
pub fn error(message: impl Into<String>) -> Result<Outcome, ToolError> {
    Ok(Err(message.into()))
}

/// The arguments' validation errors as the tool would report them without the request class's
/// `messages()`: the custom texts of these fields' rules give way to Laravel's defaults.
pub async fn without_custom_messages<T>(
    result: laravel::Result<T>,
    defaults: &[(&str, &str, &str)],
) -> laravel::Result<T> {
    let error = match result {
        Ok(value) => return Ok(value),
        Err(error) => error,
    };
    let Some(invalid) = error.downcast_ref::<InvalidInput>() else {
        return Err(error);
    };
    let mut replaced = InvalidInput::new();
    for (field, messages) in invalid.errors() {
        for message in messages {
            let mut default = None;
            for (name, custom, rule) in defaults {
                if name == field && crate::localization::trans(custom).await? == *message {
                    default = Some(*rule);
                }
            }
            let message = match default {
                Some(rule) => {
                    let attribute = crate::php::validate::attribute_name(field).await?;
                    crate::localization::trans_with(&format!("validation.{rule}"), &[("attribute", &attribute)]).await?
                }
                None => message.clone(),
            };
            replaced.add(field.clone(), message);
        }
    }

    Err(replaced.into())
}
