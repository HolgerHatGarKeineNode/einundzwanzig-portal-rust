//! Eloquent's `toArray()` of the PHP app's models, for the tools that answer with a bare model
//! (`Response::json($model)`) instead of a resource, and the generic reads and writes of the
//! `super-admin-*` tools. `models.json` holds what the PHP models declare: table, primary key,
//! casts, hidden attributes, date columns and the traits whose listeners a save runs.
//!
//! A row is read the way PDO hands it to Eloquent: integers and booleans typed, floats as floats,
//! everything else, `numeric` included, as the text Postgres prints.

mod write;

use std::sync::LazyLock;

use laravel::db::sqlx::{AssertSqlSafe, Postgres};
use serde::Deserialize;
use serde_json::{Map, Value};

pub use write::{SaveError, save};

/// A model's raw attributes, column by column in table order.
pub type Row = Map<String, Value>;

#[derive(Deserialize)]
pub struct Model {
    pub key: String,
    pub class: String,
    pub table: String,
    pub primary_key: String,
    hidden: Vec<String>,
    casts: Map<String, Value>,
    dates: Vec<String>,
    timestamps: bool,
    traits: Vec<String>,
}

impl Model {
    /// `getCasts()`, as `describe-model` lists them.
    pub fn casts(&self) -> &Map<String, Value> {
        &self.casts
    }

    fn cast(&self, column: &str) -> Option<&str> {
        self.casts.get(column).and_then(Value::as_str)
    }

    fn uses(&self, model_trait: &str) -> bool {
        self.traits.iter().any(|name| name == model_trait)
    }

    /// `isDateAttribute`: a date column, or one with a `date`/`datetime` cast.
    fn is_date(&self, column: &str) -> bool {
        self.dates.iter().any(|date| date == column)
            || matches!(
                self.cast(column),
                Some("date" | "datetime" | "immutable_date" | "immutable_datetime")
            )
    }

    /// `class_basename($class)`.
    pub fn basename(&self) -> &str {
        self.class.rsplit('\\').next().unwrap_or(&self.class)
    }
}

static MODELS: LazyLock<Vec<Model>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("models.json")).expect("models.json describes the PHP app's models")
});

/// Every model in `app/Models`, sorted by key as `SuperAdminModels::list()` sorts them.
pub fn models() -> &'static [Model] {
    &MODELS
}

fn model(key: &str) -> laravel::Result<&'static Model> {
    MODELS
        .iter()
        .find(|model| model.key == key)
        .ok_or_else(|| laravel::Error::msg(format!("no model {key}")))
}

/// `SuperAdminModels::resolve`: the class basename or the table, case, `-`, `_` and spaces
/// ignored, after the last backslash.
pub fn resolve(name: &str) -> Option<&'static Model> {
    if crate::php::trim(name).is_empty() {
        return None;
    }
    let normalise = |value: &str| value.to_lowercase().replace(['-', '_', ' '], "");
    let wanted = normalise(name.rsplit('\\').next().unwrap_or(name));

    // The index maps basenames, then tables, of every model in order; a later entry wins.
    MODELS
        .iter()
        .flat_map(|model| [(normalise(model.basename()), model), (normalise(&model.table), model)])
        .filter(|(key, _)| *key == wanted)
        .map(|(_, model)| model)
        .next_back()
}

/// One row of `Schema::getColumns()`.
pub struct Column {
    pub name: String,
    pub type_name: String,
    pub nullable: bool,
    pub default: Option<String>,
    /// The type without modifiers, which a bound text parameter is cast to.
    base_type: String,
}

/// `Schema::getColumns($table)`: the Postgres grammar's catalog query, in column order.
pub async fn columns(table: &str) -> laravel::Result<Vec<Column>> {
    let rows = crate::mcp::tools::rows(
        "select a.attname as name, t.typname as type_name, format_type(a.atttypid, null) as base_type, \
         not a.attnotnull as nullable, \
         (select pg_get_expr(adbin, adrelid) from pg_attrdef where c.oid = pg_attrdef.adrelid and pg_attrdef.adnum = a.attnum) as default, \
         a.attgenerated <> '' as generated \
         from pg_attribute a, pg_class c, pg_type t, pg_namespace n \
         where c.relname = $1 and n.nspname = current_schema() and a.attnum > 0 and a.attrelid = c.oid \
         and a.atttypid = t.oid and n.oid = c.relnamespace order by a.attnum"
            .to_owned(),
        &[table.to_owned()],
    )
    .await?;

    Ok(rows
        .into_iter()
        .map(|row| {
            let text = |key: &str| row.get(key).and_then(Value::as_str).map(str::to_owned);
            let generated = row.get("generated").and_then(Value::as_bool).unwrap_or(false);
            Column {
                name: text("name").unwrap_or_default(),
                type_name: text("type_name").unwrap_or_default(),
                nullable: row.get("nullable").and_then(Value::as_bool).unwrap_or(false),
                default: if generated { None } else { text("default") },
                base_type: text("base_type").unwrap_or_default(),
            }
        })
        .collect())
}

/// `"name"`, the grammar's `wrap`.
fn quote(identifier: &str) -> String {
    format!("\"{}\"", identifier.replace('"', "\"\""))
}

/// A bound parameter as Postgres reads an untyped one in place of this column.
fn parameter(index: usize, column: Option<&Column>) -> String {
    match column {
        Some(column) => format!("CAST(${index} AS {})", column.base_type),
        None => format!("${index}"),
    }
}

/// The SQL of the `index`th parameter compared with or stored in `column`.
pub fn cast_parameter(index: usize, column: &Column) -> String {
    parameter(index, Some(column))
}

/// The value as Laravel binds it: `prepareBindings` turns a bool into `0`/`1`, PDO sends the
/// rest as text. An array can't be bound.
fn binding(value: &Value) -> Result<Option<String>, &'static str> {
    match value {
        Value::Null => Ok(None),
        Value::Bool(flag) => Ok(Some(if *flag { "1" } else { "0" }.to_owned())),
        Value::Array(_) | Value::Object(_) => Err("Array to string conversion"),
        scalar => Ok(super::protocol::php_string(scalar)),
    }
}

/// `select * from <table> where <condition> [order by] [limit]`, each row as PDO returns it.
async fn fetch(
    model: &Model,
    condition: &str,
    bindings: &[Option<String>],
    tail: &str,
) -> laravel::Result<(Vec<Column>, Vec<Row>)> {
    let columns = columns(&model.table).await?;
    if columns.is_empty() {
        return Err(laravel::Error::msg(format!("table {} has no columns", model.table)));
    }
    let list: Vec<String> = columns
        .iter()
        .map(|column| format!("q.{}::text", quote(&column.name)))
        .collect();
    let sql = format!(
        "select coalesce(json_agg(array[{}]), '[]'::json) from (select * from {} where {condition}{tail}) as q",
        list.join(", "),
        quote(&model.table)
    );
    let mut query = laravel::db::default_connection_for::<Postgres>()?.query(AssertSqlSafe(sql));
    for binding in bindings {
        query = query.bind(binding.clone());
    }
    let Value::Array(found) = query.scalar::<Value>().await?.unwrap_or_default() else {
        return Ok((columns, Vec::new()));
    };

    let mut rows = Vec::with_capacity(found.len());
    for values in found {
        let Value::Array(values) = values else { continue };
        let mut row = Row::new();
        for (column, value) in columns.iter().zip(values) {
            row.insert(column.name.clone(), pdo_value(&column.type_name, value));
        }
        if model.key == "user" {
            decrypt_user(&mut row).await?;
        }
        rows.push(row);
    }

    Ok((columns, rows))
}

/// The PHP value PDO's pgsql driver makes of a column's text.
fn pdo_value(type_name: &str, text: Value) -> Value {
    let Value::String(text) = text else {
        return Value::Null;
    };
    match type_name {
        "int2" | "int4" | "int8" | "oid" => text.parse::<i64>().map_or(Value::String(text), Value::from),
        "bool" => Value::Bool(text == "true"),
        "float4" | "float8" => match text.parse::<f64>() {
            Ok(float) if float.is_finite() => Value::from(float),
            _ => Value::String(text),
        },
        _ => Value::String(text),
    }
}

/// spatie/laravel-ciphersweet's `retrieved` listener: `email` and `public_key` in plaintext.
async fn decrypt_user(row: &mut Row) -> laravel::Result<()> {
    let ciphersweet = laravel::resolve::<crate::ciphersweet::CipherSweet>().await?;
    for field in ["email", "public_key"] {
        if let Some(Value::String(ciphertext)) = row.get(field)
            && !ciphertext.is_empty()
        {
            let plaintext = ciphersweet.field("users", field).decrypt(ciphertext)?;
            row.insert(field.to_owned(), Value::String(plaintext));
        }
    }

    Ok(())
}

/// The rows of a model, `toArray()`ed.
pub async fn select(
    key: &str,
    condition: &str,
    bindings: &[Option<String>],
    order: Option<&str>,
    limit: Option<i64>,
) -> laravel::Result<Vec<Row>> {
    let model = model(key)?;
    let mut tail = String::new();
    if let Some(order) = order {
        tail.push_str(&format!(" order by {order}"));
    }
    if let Some(limit) = limit {
        tail.push_str(&format!(" limit {limit}"));
    }
    let (_, rows) = fetch(model, condition, bindings, &tail).await?;

    rows.into_iter().map(|row| to_array(model, row)).collect()
}

/// `Model::find($id)` as the PHP app reads the key: a value Postgres can't read as the key's type
/// fails the query.
pub async fn find(model: &Model, id: &Value) -> laravel::Result<Option<Row>> {
    let columns = columns(&model.table).await?;
    let key = columns.iter().find(|column| column.name == model.primary_key);
    let Ok(binding) = binding(id) else {
        return Err(laravel::Error::msg("Array to string conversion"));
    };
    if binding.is_none() {
        return Ok(None);
    }
    let condition = format!("{} = {}", quote(&model.primary_key), parameter(1, key));
    let (_, mut rows) = fetch(model, &condition, &[binding], " limit 1").await?;

    Ok(rows.pop())
}

/// `$model->fresh()->toArray()` by key.
pub async fn fresh(key: &str, id: i64) -> laravel::Result<Value> {
    let model = model(key)?;
    match find(model, &Value::from(id)).await? {
        Some(row) => Ok(Value::Object(to_array(model, row)?)),
        None => Ok(Value::Null),
    }
}

/// An eager-loaded `belongsTo` limited to some columns (`with('city:id,name')`), as its
/// `toArray()`: the integer columns typed, `null` without a related row.
pub async fn partial(table: &str, columns: &[&str], key: Option<&Value>) -> laravel::Result<Value> {
    let Some(id) = key.and_then(Value::as_i64) else {
        return Ok(Value::Null);
    };
    let list: Vec<String> = columns.iter().map(|column| quote(column)).collect();
    let rows = crate::mcp::tools::rows(
        format!("select {} from {} where \"id\" = {id}", list.join(", "), quote(table)),
        &[],
    )
    .await?;

    Ok(rows.into_iter().next().map_or(Value::Null, Value::Object))
}

/// The raw attributes as `attributesToArray()` serializes them: hidden ones dropped, dates in
/// Carbon's JSON form, and every cast applied.
pub fn to_array(model: &Model, row: Row) -> laravel::Result<Row> {
    let mut array = Row::new();
    for (column, value) in row {
        if model.hidden.contains(&column) {
            continue;
        }
        let value = if value.is_null() {
            value
        } else if model.dates.contains(&column) {
            serialize_date(&value)?
        } else {
            match model.cast(&column) {
                Some(cast) => cast_for_array(cast, value)?,
                None => value,
            }
        };
        array.insert(column, crate::php::json::round_trip(&value));
    }

    Ok(array)
}

/// `castAttribute`, then `serializeDate` for a date cast.
fn cast_for_array(cast: &str, value: Value) -> laravel::Result<Value> {
    Ok(match cast {
        "int" | "integer" => Value::from(super::protocol::php_int(&value)),
        "float" | "real" | "double" => crate::php::json::float(float(&value)),
        "string" => super::protocol::php_string(&value).map_or(value, Value::String),
        "bool" | "boolean" => Value::Bool(truthy(&value)),
        "array" | "json" => match &value {
            Value::String(text) => serde_json::from_str::<Value>(text)
                .map(|decoded| crate::php::json::array_cast(&decoded))
                .unwrap_or(Value::Null),
            _ => Value::Null,
        },
        "date" | "datetime" | "immutable_date" | "immutable_datetime" if truthy(&value) => serialize_date(&value)?,
        cast if cast.starts_with("decimal:") => {
            let places = cast["decimal:".len()..].parse::<usize>().unwrap_or(0);
            let text = super::protocol::php_string(&value).unwrap_or_default();
            Value::String(decimal(&text, places).ok_or_else(|| laravel::Error::msg("not a decimal"))?)
        }
        _ => value,
    })
}

/// PHP's `(float)`.
fn float(value: &Value) -> f64 {
    match value {
        Value::Number(number) => number.as_f64().unwrap_or(0.0),
        Value::String(text) => crate::php::float_cast(text),
        Value::Bool(flag) => f64::from(u8::from(*flag)),
        _ => 0.0,
    }
}

/// PHP's `(bool)`.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        Value::String(text) => !text.is_empty() && text != "0",
        Value::Array(list) => !list.is_empty(),
        Value::Object(map) => !map.is_empty(),
    }
}

/// Carbon's `toJSON()` of the date Eloquent parses from the column.
fn serialize_date(value: &Value) -> laravel::Result<Value> {
    let text = super::protocol::php_string(value).unwrap_or_default();
    let date =
        crate::php::date::parse(&text).ok_or_else(|| laravel::Error::msg(format!("Could not parse '{text}'")))?;
    Ok(Value::String(date.strftime("%Y-%m-%dT%H:%M:%S%.6fZ").to_string()))
}

/// brick/math's `BigDecimal::of($value)->toScale($places, RoundingMode::HALF_UP)`.
fn decimal(text: &str, places: usize) -> Option<String> {
    let text = text.trim();
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    if whole.is_empty() && fraction.is_empty()
        || !whole.bytes().chain(fraction.bytes()).all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let mut kept: Vec<u8> = whole
        .bytes()
        .chain(fraction.bytes().chain(std::iter::repeat(b'0')).take(places))
        .collect();
    if fraction.as_bytes().get(places).is_some_and(|digit| *digit >= b'5') {
        let mut index = kept.len();
        loop {
            if index == 0 {
                kept.insert(0, b'1');
                break;
            }
            index -= 1;
            if kept[index] == b'9' {
                kept[index] = b'0';
            } else {
                kept[index] += 1;
                break;
            }
        }
    }
    let split = kept.len() - places;
    let whole = std::str::from_utf8(&kept[..split]).ok()?.trim_start_matches('0');
    let whole = if whole.is_empty() { "0" } else { whole };
    let fraction = std::str::from_utf8(&kept[split..]).ok()?;
    let zero = kept.iter().all(|digit| *digit == b'0');
    let sign = if negative && !zero { "-" } else { "" };

    Some(if places == 0 {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{fraction}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_rounds_half_up_to_the_scale() {
        assert_eq!(decimal("52.52000665", 7).as_deref(), Some("52.5200067"));
        assert_eq!(decimal("-0.00000004", 7).as_deref(), Some("0.0000000"));
        assert_eq!(decimal("9.99999995", 7).as_deref(), Some("10.0000000"));
        assert_eq!(decimal("13", 2).as_deref(), Some("13.00"));
        assert_eq!(decimal("abc", 2), None);
    }

    #[test]
    fn resolve_matches_basename_or_table_loosely() {
        assert_eq!(
            resolve("Meetup-Event").map(|model| model.key.as_str()),
            Some("meetup-event")
        );
        assert_eq!(
            resolve("meetup_events").map(|model| model.key.as_str()),
            Some("meetup-event")
        );
        assert_eq!(
            resolve("App\\Models\\City").map(|model| model.key.as_str()),
            Some("city")
        );
        assert!(resolve("  ").is_none());
        assert!(resolve("nope").is_none());
    }
}
