pub mod city;
pub mod course;
pub mod course_event;
pub mod lecturer;
pub mod meetup;
pub mod meetup_event;
pub mod meetup_event_list;
pub mod upload;

use laravel::prelude::*;
use serde_json::{Map, Value};

use crate::php::validate;

/// Event dates lie before this day, in the forms and the API alike. The clock ends near
/// 9999-12-30T22:00Z, so the PHP app's late dates in the year 9999 failed with a 500 here.
pub const END_OF_CALENDAR: &str = "2100-01-01";

/// The request body as Laravel's input middleware hands it to a form request: strings trimmed,
/// blank ones `null`. A body that isn't a JSON object holds no fields.
pub fn input(request: &Request) -> Map<String, Value> {
    let mut input = request.parse::<Map<String, Value>>().unwrap_or_default();
    input.values_mut().for_each(validate::clean);
    input
}

/// The query string as [`input`] hands a body on: a GET's fields for the same rules.
pub fn query_input(request: &Request) -> Map<String, Value> {
    let mut input = crate::php::query::parse(request.uri().query().unwrap_or_default());
    input.values_mut().for_each(validate::clean);
    input
}

/// A form request's failed `authorize()`.
pub fn unauthorized() -> laravel::Error {
    laravel::abort_with(403, "This action is unauthorized.")
}
