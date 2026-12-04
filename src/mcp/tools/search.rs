//! The `Search` tools: `SearchMeetupsTool`, `SearchCitiesTool`, `SearchLecturersTool`,
//! `SearchCoursesTool`, `ListCountriesTool` and `ListEventTagsTool`. Each runs the SQL the PHP
//! app's query builder compiles, so the rows and their order are the database's.

use serde_json::{Map, Value, json};

use super::resolve::rows;
use super::{Args, Outcome, ToolError};
use crate::http::resources::{TagResource, first_media_url};
use crate::models::{Course, Lecturer, Tag};

const EVENT_TAG_TYPE: &str = "meetup_event";

pub async fn meetups(args: Args) -> Result<Outcome, ToolError> {
    let (condition, bindings) = match args.get("search") {
        Some(Value::String(search)) if !search.is_empty() => (
            r#" where (LOWER(name) LIKE $1 or exists (select * from "cities" where "meetups"."city_id" = "cities"."id" and LOWER(cities.name) LIKE $1))"#,
            vec![format!("%{}%", crate::php::trim(search).to_lowercase())],
        ),
        _ => ("", Vec::new()),
    };
    let meetups = rows(
        format!(r#"select "id", "name", "city_id", "slug" from "meetups"{condition} order by "name" asc limit 10"#),
        &bindings,
    )
    .await?;
    let mut data = Vec::with_capacity(meetups.len());
    for meetup in meetups {
        let city = related("cities", r#""id", "name", "country_id""#, meetup.get("city_id")).await?;
        let country = match &city {
            Some(city) => related("countries", r#""id", "name""#, city.get("country_id")).await?,
            None => None,
        };
        let name_of =
            |row: Option<Map<String, Value>>| row.and_then(|mut row| row.remove("name")).unwrap_or(Value::Null);
        data.push(json!({
            "id": meetup.get("id"),
            "name": meetup.get("name"),
            "city": name_of(city),
            "country": name_of(country),
        }));
    }

    super::json(data)
}

pub async fn cities(args: Args) -> Result<Outcome, ToolError> {
    let (condition, bindings) = like_name(&args)?;
    let cities = rows(
        format!(r#"select "id", "name", "country_id" from "cities"{condition} order by "name" asc limit 10"#),
        &bindings,
    )
    .await?;
    let mut data = Vec::with_capacity(cities.len());
    for mut city in cities {
        let country = related("countries", r#""id", "name""#, city.get("country_id")).await?;
        city.insert("country".to_owned(), country.map_or(Value::Null, Value::Object));
        data.push(Value::Object(city));
    }

    super::json(data)
}

pub async fn lecturers(args: Args) -> Result<Outcome, ToolError> {
    let (condition, bindings) = like_name(&args)?;
    let found = rows(
        format!(r#"select "id", "name" from "lecturers"{condition} order by "name" asc limit 10"#),
        &bindings,
    )
    .await?;
    let ids = ids(&found)?;
    let lecturers = Lecturer::query()
        .filter(Lecturer::id.is_in(ids))
        .with(Lecturer::media)
        .get()
        .await?;
    let mut data = Vec::with_capacity(found.len());
    for mut row in found {
        let lecturer = lecturers
            .iter()
            .find(|lecturer| row.get("id").and_then(Value::as_i64) == Some(lecturer.id))
            .ok_or(ToolError::Internal)?;
        let image = first_media_url(&lecturer.media, "avatar", "thumb").await?;
        row.insert("image".to_owned(), Value::String(image));
        // `getFirstMediaUrl` loaded the `media` relation, so `toArray()` serializes it after the attributes.
        row.insert("media".to_owned(), super::media_array(&lecturer.media).await?);
        data.push(Value::Object(row));
    }

    super::json(data)
}

pub async fn courses(args: Args) -> Result<Outcome, ToolError> {
    let (mut condition, mut bindings) = like_name(&args)?;
    // `when($userId !== null, where('created_by', (int) $userId))`, compiled before the search.
    if let Some(user_id) = args.get("user_id").filter(|value| !value.is_null()) {
        let user_id = super::super::protocol::php_int(user_id);
        condition = match condition.strip_prefix(" where ") {
            Some(search) => format!(r#" where "created_by" = {user_id} and {search}"#),
            None => format!(r#" where "created_by" = {user_id}"#),
        };
        bindings.truncate(1);
    }
    let found = rows(
        format!(r#"select "id", "name" from "courses"{condition} order by "name" asc limit 10"#),
        &bindings,
    )
    .await?;
    let ids = ids(&found)?;
    let courses = Course::query()
        .filter(Course::id.is_in(ids))
        .with(Course::media)
        .get()
        .await?;
    let mut data = Vec::with_capacity(found.len());
    for mut row in found {
        let course = courses
            .iter()
            .find(|course| row.get("id").and_then(Value::as_i64) == Some(course.id))
            .ok_or(ToolError::Internal)?;
        let image = first_media_url(&course.media, "logo", "thumb").await?;
        row.insert("image".to_owned(), Value::String(image));
        // `getFirstMediaUrl` loaded the `media` relation, so `toArray()` serializes it after the attributes.
        row.insert("media".to_owned(), super::media_array(&course.media).await?);
        data.push(Value::Object(row));
    }

    super::json(data)
}

pub async fn countries(args: Args) -> Result<Outcome, ToolError> {
    let (condition, bindings) = match search(&args)? {
        Some(search) => (
            r#" where "name"::text ilike $1 or "code"::text ilike $1"#,
            vec![format!("%{search}%")],
        ),
        None => ("", Vec::new()),
    };
    let countries = rows(
        format!(r#"select "id", "name", "code" from "countries"{condition} order by "name" asc limit 10"#),
        &bindings,
    )
    .await?;
    let mut data = Vec::with_capacity(countries.len());
    for mut country in countries {
        let code = country.get("code").map(super::text).transpose()?.unwrap_or_default();
        let flag = crate::http::url::to(&format!("vendor/blade-flags/country-{code}.svg"));
        country.insert("flag".to_owned(), Value::String(flag));
        data.push(Value::Object(country));
    }

    super::json(data)
}

/// The selectable event tags in the moderation sequence, the featured block first.
pub async fn event_tags() -> Result<Outcome, ToolError> {
    let mut tags = Tag::query()
        .filter(Tag::kind.eq(EVENT_TAG_TYPE))
        .order_by(Tag::order_column)
        .get()
        .await?;
    tags.sort_by_key(|tag| !tag.featured);

    super::json(tags.iter().map(|tag| TagResource::new(tag, None)).collect::<Vec<_>>())
}

/// `$request->get('search')` when truthy, as PHP interpolates it into the pattern.
fn search(args: &Args) -> Result<Option<String>, ToolError> {
    let truthy = match args.get("search") {
        None | Some(Value::Null | Value::Bool(false)) => false,
        Some(Value::String(text)) => !text.is_empty() && text != "0",
        Some(Value::Number(number)) => number.as_f64() != Some(0.0),
        Some(Value::Array(list)) => !list.is_empty(),
        Some(Value::Object(map)) => !map.is_empty(),
        Some(Value::Bool(true)) => true,
    };
    match args.get("search") {
        Some(value) if truthy => super::text(value).map(Some),
        _ => Ok(None),
    }
}

/// `whereLike('name', "%{$search}%")`.
fn like_name(args: &Args) -> Result<(String, Vec<String>), ToolError> {
    Ok(match search(args)? {
        Some(search) => (
            r#" where "name"::text ilike $1"#.to_owned(),
            vec![format!("%{search}%")],
        ),
        None => (String::new(), Vec::new()),
    })
}

/// An eager-loaded `belongsTo` with a column list: the related row, or none.
async fn related(table: &str, columns: &str, key: Option<&Value>) -> Result<Option<Map<String, Value>>, ToolError> {
    let Some(id) = key.and_then(Value::as_i64) else {
        return Ok(None);
    };

    Ok(
        rows(format!(r#"select {columns} from "{table}" where "id" = {id}"#), &[])
            .await?
            .into_iter()
            .next(),
    )
}

fn ids(rows: &[Map<String, Value>]) -> Result<Vec<i64>, ToolError> {
    rows.iter()
        .map(|row| row.get("id").and_then(Value::as_i64).ok_or(ToolError::Internal))
        .collect()
}
