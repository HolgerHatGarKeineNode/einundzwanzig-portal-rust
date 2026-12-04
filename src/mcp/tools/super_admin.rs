//! The `super-admin-*` tools: list, describe, read and write any model of the PHP app, without
//! ownership checks, for super admins only. Passwords, tokens, roles and the creator stay out of
//! reach.

use laravel::model::MorphType;
use serde_json::{Map, Value, json};

use super::{Args, Outcome, ToolError, error, text};
use crate::mcp::records::{self, Model, Row, SaveError};
use crate::models::{Media, Meetup, Role, User};

/// `SuperAdminModels::PROTECTED_ATTRIBUTES`.
const PROTECTED_ATTRIBUTES: [&str; 14] = [
    "password",
    "remember_token",
    "two_factor_secret",
    "two_factor_recovery_codes",
    "two_factor_confirmed_at",
    "role",
    "roles",
    "token",
    "refresh_token",
    "secret",
    "k1",
    "email_verified_at",
    "nostr",
    "created_by",
];

pub async fn list_models(user: &User) -> Result<Outcome, ToolError> {
    if let Some(denied) = deny_unless_super_admin(user).await? {
        return denied;
    }

    super::json(
        sorted_models()
            .iter()
            .map(|model| json!({ "key": model.key, "class": model.class, "table": model.table }))
            .collect::<Vec<_>>(),
    )
}

pub async fn describe_model(args: Args, user: &User) -> Result<Outcome, ToolError> {
    if let Some(denied) = deny_unless_super_admin(user).await? {
        return denied;
    }
    let model = match resolve_model(&args)? {
        Ok(model) => model,
        Err(message) => return error(message),
    };
    let columns: Vec<Value> = records::columns(&model.table)
        .await?
        .into_iter()
        .map(|column| {
            json!({
                "name": column.name,
                "type": column.type_name,
                "nullable": column.nullable,
                "default": column.default,
            })
        })
        .collect();

    super::json(json!({
        "model": model.basename(),
        "class": model.class,
        "table": model.table,
        "primary_key": model.primary_key,
        "columns": columns,
        "casts": model.casts(),
    }))
}

pub async fn list_records(args: Args, user: &User) -> Result<Outcome, ToolError> {
    if let Some(denied) = deny_unless_super_admin(user).await? {
        return denied;
    }
    let model = match resolve_model(&args)? {
        Ok(model) => model,
        Err(message) => return error(message),
    };
    let columns = records::columns(&model.table).await?;
    let names: Vec<&str> = columns.iter().map(|column| column.name.as_str()).collect();

    // `->where($filters->only($columns)->all())`: one `=` per column, `null` as `is null`, an
    // array by its first value.
    let mut conditions = Vec::new();
    let mut bindings = Vec::new();
    for (column, value) in array_cast(args.get("filters")) {
        let Some(column) = columns.iter().find(|candidate| candidate.name == column) else {
            continue;
        };
        let quoted = format!("\"{}\"", column.name.replace('"', "\"\""));
        if value.is_null() {
            conditions.push(format!("{quoted} is null"));
            continue;
        }
        bindings.push(match first_scalar(value) {
            Value::Null => None,
            Value::Bool(flag) => Some(if flag { "1" } else { "0" }.to_owned()),
            scalar => Some(text(&scalar)?),
        });
        conditions.push(format!(
            "{quoted} = {}",
            records::cast_parameter(bindings.len(), column)
        ));
    }
    let condition = if conditions.is_empty() {
        "true".to_owned()
    } else {
        conditions.join(" and ")
    };
    let limit = match args.get("limit") {
        None | Some(Value::Null) => 25,
        Some(limit) => super::super::protocol::php_int(limit),
    }
    .clamp(1, 100);
    // `latest()` on the key, else on `created_at`, else unordered.
    let order = [model.primary_key.as_str(), "created_at"]
        .into_iter()
        .find(|column| names.contains(column))
        .map(|column| format!("\"{column}\" desc"));

    let mut found = records::select(&model.key, &condition, &bindings, order.as_deref(), Some(limit)).await?;
    if let Some(first) = found.first_mut() {
        mutator_cache_side_effects(model, first).await?;
    }

    super::json(json!({
        "model": model.basename(),
        "count": found.len(),
        "records": found,
    }))
}

pub async fn show_record(args: Args, user: &User) -> Result<Outcome, ToolError> {
    if let Some(denied) = deny_unless_super_admin(user).await? {
        return denied;
    }
    let model = match resolve_model(&args)? {
        Ok(model) => model,
        Err(message) => return error(message),
    };
    let id = args.get("id").cloned().unwrap_or(Value::Null);
    // `find([...])` is `findMany`: a collection, never `null`.
    if let Value::Array(ids) = &id {
        let mut found = Vec::new();
        for id in ids {
            if let Some(row) = records::find(model, id).await? {
                found.push(records::to_array(model, row)?);
            }
        }
        if let Some(first) = found.first_mut() {
            mutator_cache_side_effects(model, first).await?;
        }
        return super::json(found);
    }
    match records::find(model, &id).await? {
        Some(row) => super::json(serialized(model, row).await?),
        None => not_found(model, &id),
    }
}

pub async fn create_record(args: Args, user: &User) -> Result<Outcome, ToolError> {
    if let Some(denied) = deny_unless_super_admin(user).await? {
        return denied;
    }
    let model = match resolve_model(&args)? {
        Ok(model) => model,
        Err(message) => return error(message),
    };
    let attributes = array_cast(args.get("attributes"));
    if attributes.is_empty() {
        return error("Bitte \"attributes\" mit den zu setzenden Feldern angeben.");
    }
    if let Some(blocked) = reject_protected_attributes(&attributes) {
        return blocked;
    }

    match records::save(model, None, &attributes, user).await {
        Ok(key) => fresh(model, &key).await,
        Err(failure) => failed("Anlegen fehlgeschlagen: ", failure),
    }
}

pub async fn update_record(args: Args, user: &User) -> Result<Outcome, ToolError> {
    if let Some(denied) = deny_unless_super_admin(user).await? {
        return denied;
    }
    let model = match resolve_model(&args)? {
        Ok(model) => model,
        Err(message) => return error(message),
    };
    let id = args.get("id").cloned().unwrap_or(Value::Null);
    let found = match &id {
        Value::Array(_) => None,
        id => records::find(model, id).await?,
    };
    if found.is_none() && !id.is_array() {
        return not_found(model, &id);
    }
    let attributes = array_cast(args.get("attributes"));
    if attributes.is_empty() {
        return error("Bitte \"attributes\" mit den zu ändernden Feldern angeben.");
    }
    if let Some(blocked) = reject_protected_attributes(&attributes) {
        return blocked;
    }
    let Some(row) = found else {
        return error(
            "Aktualisieren fehlgeschlagen: Method Illuminate\\Database\\Eloquent\\Collection::forceFill does not exist.",
        );
    };

    match records::save(model, Some(row), &attributes, user).await {
        Ok(key) => fresh(model, &key).await,
        Err(failure) => failed("Aktualisieren fehlgeschlagen: ", failure),
    }
}

/// `denyUnlessSuperAdmin`.
async fn deny_unless_super_admin(user: &User) -> Result<Option<Result<Outcome, ToolError>>, ToolError> {
    if user.has_role(Role::SUPER_ADMIN).await? {
        return Ok(None);
    }

    Ok(Some(error("Diese Funktion ist nur für Super-Admins verfügbar.")))
}

fn sorted_models() -> Vec<&'static Model> {
    let mut models: Vec<&Model> = records::models().iter().collect();
    models.sort_by(|left, right| left.key.as_bytes().cmp(right.key.as_bytes()));
    models
}

/// `resolveModel`: the model, or the message that lists the known keys.
fn resolve_model(args: &Args) -> Result<Result<&'static Model, String>, ToolError> {
    let requested = args.get("model");
    if let Some(model) = requested.and_then(Value::as_str).and_then(records::resolve) {
        return Ok(Ok(model));
    }
    let requested = match requested {
        Some(value) => text(value)?,
        None => String::new(),
    };
    let keys: Vec<&str> = sorted_models().iter().map(|model| model.key.as_str()).collect();

    Ok(Err(format!(
        "Unbekanntes Model: \"{requested}\". Verfügbar: {}.",
        keys.join(", ")
    )))
}

/// `rejectProtectedAttributes`.
fn reject_protected_attributes(attributes: &Map<String, Value>) -> Option<Result<Outcome, ToolError>> {
    let blocked: Vec<&str> = attributes
        .keys()
        .filter(|key| PROTECTED_ATTRIBUTES.contains(&key.to_lowercase().as_str()))
        .map(String::as_str)
        .collect();
    if blocked.is_empty() {
        return None;
    }

    Some(error(format!(
        "Diese Felder können nicht über die Super-Admin-Tools geändert werden: {}. Passwörter und Rollen werden über die dafür vorgesehenen Wege verwaltet.",
        blocked.join(", ")
    )))
}

fn not_found(model: &Model, id: &Value) -> Result<Outcome, ToolError> {
    error(format!(
        "Datensatz mit ID {} in {} nicht gefunden.",
        text(id)?,
        model.basename()
    ))
}

async fn fresh(model: &Model, key: &Value) -> Result<Outcome, ToolError> {
    let row = records::find(model, key).await?.ok_or(ToolError::Internal)?;

    super::json(serialized(model, row).await?)
}

/// The `toArray()` of the only record a tool serializes.
async fn serialized(model: &Model, row: Row) -> laravel::Result<Row> {
    let mut array = records::to_array(model, row)?;
    mutator_cache_side_effects(model, &mut array).await?;

    Ok(array)
}

/// The first `toArray()` of a model class in a request builds Eloquent's mutator cache by calling
/// every `Attribute` method on that very record. `Meetup::logoSquare()` calls `getFirstMedia()`
/// outside its getter, so the first meetup serialized carries the `media` relation it loaded.
async fn mutator_cache_side_effects(model: &Model, array: &mut Row) -> laravel::Result<()> {
    if model.key != "meetup" {
        return Ok(());
    }
    let Some(id) = array.get("id").and_then(Value::as_i64) else {
        return Ok(());
    };
    let media = Media::query()
        .filter(Media::model_type.eq(MorphType::of::<Meetup>()) & Media::model_id.eq(id))
        .get()
        .await?;
    array.insert("media".to_owned(), super::media_array(&media).await?);

    Ok(())
}

fn failed(prefix: &str, failure: SaveError) -> Result<Outcome, ToolError> {
    match failure {
        SaveError::Thrown(message) => error(format!("{prefix}{message}")),
        SaveError::Failed(failure) => error(format!("{prefix}{failure}")),
    }
}

/// PHP's `(array)` of a decoded argument: a map stays, a list is keyed by position, a scalar
/// becomes a one-entry array, `null` an empty one.
fn array_cast(value: Option<&Value>) -> Map<String, Value> {
    match value {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(map)) => map.clone(),
        Some(Value::Array(list)) => list
            .iter()
            .enumerate()
            .map(|(index, value)| (index.to_string(), value.clone()))
            .collect(),
        Some(scalar) => Map::from_iter([("0".to_owned(), scalar.clone())]),
    }
}

/// `flattenValue`: an array binds `head(Arr::flatten($value))`, `false` when it is empty.
fn first_scalar(value: Value) -> Value {
    let first = match value {
        Value::Array(list) => list.into_iter().next(),
        Value::Object(map) => map.into_iter().next().map(|(_, value)| value),
        scalar => return scalar,
    };
    match first {
        Some(value) => first_scalar(value),
        None => Value::Bool(false),
    }
}
