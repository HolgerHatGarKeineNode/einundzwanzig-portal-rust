//! `ResolvesEntities`: the tools take names, not ids, and answer an unknown or ambiguous name with
//! the choices instead of an error code. Every lookup runs the PHP trait's SQL on the model's
//! table, so the matches and their order are the database's, as in the PHP app.

use laravel::db::sqlx::{AssertSqlSafe, Postgres};
use serde_json::{Map, Value};

use super::{Args, ToolError, present, text};
use crate::models::{City, User};

/// The rows a name may resolve to: a table and the SQL condition that scopes it. The condition
/// holds no input, only ids the server knows.
#[derive(Clone)]
pub struct Scope {
    table: &'static str,
    condition: String,
}

impl Scope {
    pub fn all(table: &'static str) -> Self {
        Self {
            table,
            condition: "TRUE".to_owned(),
        }
    }

    /// `where('created_by', $user->id)`.
    pub fn owned(table: &'static str, user: &User) -> Self {
        Self {
            table,
            condition: format!("created_by = {}", user.id),
        }
    }

    pub fn condition(&self) -> &str {
        &self.condition
    }

    /// `where($column, $id)`.
    pub fn where_column(table: &'static str, column: &'static str, id: i64) -> Self {
        Self {
            table,
            condition: format!("{column} = {id}"),
        }
    }

    /// `Meetup::associatedWith($userId)`: created by the user, or on their list.
    pub fn meetups_associated_with(user: &User) -> Self {
        Self {
            table: "meetups",
            condition: format!(
                "(created_by = {id} OR EXISTS (SELECT 1 FROM meetup_user WHERE meetup_user.meetup_id = meetups.id AND meetup_user.user_id = {id}))",
                id = user.id
            ),
        }
    }

    /// `Meetup::ledBy($userId)`.
    pub fn meetups_led_by(user: &User) -> Self {
        Self {
            table: "meetups",
            condition: format!(
                "EXISTS (SELECT 1 FROM meetup_user WHERE meetup_user.meetup_id = meetups.id AND meetup_user.user_id = {} AND meetup_user.is_leader = true)",
                user.id
            ),
        }
    }
}

/// A resolved id, or the message the tool answers with.
pub type Resolved = Result<i64, String>;

/// `resolveOwnedByName`: an `id` finds any row, else the name among the user's own rows.
pub async fn owned_by_name(
    args: &Args,
    table: &'static str,
    user: &User,
    label: &str,
    name_param: &str,
) -> Result<Resolved, ToolError> {
    if let Some(id) = by_id(&Scope::all(table), args).await? {
        return Ok(Ok(id));
    }

    by_name_or_options(&Scope::owned(table, user), args, label, name_param).await
}

/// `resolveInScope`: id and name both within the scope.
pub async fn in_scope(scope: &Scope, args: &Args, label: &str, name_param: &str) -> Result<Resolved, ToolError> {
    if let Some(id) = by_id(scope, args).await? {
        return Ok(Ok(id));
    }

    by_name_or_options(scope, args, label, name_param).await
}

/// `mergeForeignKey`: a sent `id_key` wins; else the name resolves globally and its id is merged
/// into the arguments. `None` when the tool may go on.
pub async fn merge_foreign_key(
    args: &mut Args,
    name_param: &str,
    id_key: &str,
    scope: &Scope,
    label: &str,
    required: bool,
) -> Result<Option<String>, ToolError> {
    if present(args.get(id_key)) {
        return Ok(None);
    }
    if !present(args.get(name_param)) {
        return Ok(required.then(|| format!("Bitte einen Namen für {label} angeben.")));
    }

    match global_by_name(scope, args.get(name_param), label).await? {
        Ok(id) => {
            args.insert(id_key.to_owned(), Value::from(id));
            Ok(None)
        }
        Err(message) => Ok(Some(message)),
    }
}

/// `resolveGlobalByName`: exactly one match, or a message naming up to fifteen candidates.
pub async fn global_by_name(scope: &Scope, name: Option<&Value>, label: &str) -> Result<Resolved, ToolError> {
    // The `?string $name` parameter: a scalar becomes its string, an array is a TypeError.
    let name = match name.filter(|name| !name.is_null()) {
        Some(name) => text(name)?,
        None => String::new(),
    };
    if name.is_empty() {
        return Ok(Err(format!("Bitte einen Namen für {label} angeben.")));
    }

    let matches = match_by_name(scope, &name).await?;
    match matches.as_slice() {
        [(id, _)] => Ok(Ok(*id)),
        [] => Ok(Err(format!(
            "{label} \"{name}\" wurde nicht gefunden. Nutze das passende search-Tool, um den genauen Namen zu ermitteln."
        ))),
        _ => {
            let mut candidates = Vec::new();
            for (id, row_name) in matches.iter().take(15) {
                candidates.push(if scope.table == "cities" {
                    city_label(*id).await?
                } else {
                    format!("#{id} {row_name}")
                });
            }
            Ok(Err(format!(
                "Mehrere {label} passen zu \"{name}\": {}. Bitte praeziser angeben — die Kandidaten sind oben mit ihrer id genannt.",
                candidates.join("; ")
            )))
        }
    }
}

/// `City::disambiguationLabel`, the one model that describes itself.
async fn city_label(id: i64) -> Result<String, ToolError> {
    let city = City::find(id).await?.ok_or(ToolError::Internal)?;

    Ok(crate::http::handlers::cities::disambiguation_label(&city).await?)
}

/// `(clone $scope)->whereKey($id)->first()` when the arguments carry an `id`.
async fn by_id(scope: &Scope, args: &Args) -> Result<Option<i64>, ToolError> {
    if !present(args.get("id")) {
        return Ok(None);
    }
    let Some(id) = super::key(args.get("id"))? else {
        return Ok(None);
    };
    let found = rows(
        format!(
            "SELECT id FROM {} WHERE id = $1::bigint AND {} LIMIT 1",
            scope.table, scope.condition
        ),
        &[id.to_string()],
    )
    .await?;

    Ok(found.first().and_then(|row| row.get("id")).and_then(Value::as_i64))
}

async fn by_name_or_options(scope: &Scope, args: &Args, label: &str, name_param: &str) -> Result<Resolved, ToolError> {
    let name = args.get(name_param);
    if present(name) {
        // `(string) $name`: an array is PHP's "Array to string conversion", raised as an exception.
        let name = text(name.unwrap_or(&Value::Null))?;
        let matches = match_by_name(scope, &name).await?;
        if let [(id, _)] = matches.as_slice() {
            return Ok(Ok(*id));
        }
        if matches.len() > 1 {
            let names: Vec<&str> = matches.iter().map(|(_, name)| name.as_str()).collect();
            return Ok(Err(format!(
                "Mehrere {label} passen zu \"{name}\": {}. Bitte den genauen Namen angeben.",
                names.join("; ")
            )));
        }
    }

    options_error(scope, label).await.map(Err)
}

/// `matchByName`: a case-insensitive substring match (wildcards unescaped, as in PHP), exact hits
/// first, at most 25; when any hit is exact, only the exact ones count.
async fn match_by_name(scope: &Scope, name: &str) -> Result<Vec<(i64, String)>, ToolError> {
    let needle = crate::php::trim(name).to_lowercase();
    let found = rows(
        format!(
            "SELECT id, name FROM {} WHERE {} AND LOWER(name) LIKE $1 ORDER BY CASE WHEN LOWER(name) = $2 THEN 0 ELSE 1 END LIMIT 25",
            scope.table, scope.condition
        ),
        &[format!("%{needle}%"), needle.clone()],
    )
    .await?;
    let matches: Vec<(i64, String)> = found
        .iter()
        .map(|row| {
            (
                row.get("id").and_then(Value::as_i64).unwrap_or_default(),
                row.get("name").and_then(Value::as_str).unwrap_or_default().to_owned(),
            )
        })
        .collect();
    let exact: Vec<(i64, String)> = matches
        .iter()
        .filter(|(_, name)| name.to_lowercase() == needle)
        .cloned()
        .collect();

    Ok(if exact.is_empty() { matches } else { exact })
}

/// `optionsError`: the first fifty names of the scope, or that there are none.
async fn options_error(scope: &Scope, label: &str) -> Result<String, ToolError> {
    let found = rows(
        format!(
            "SELECT name FROM {} WHERE {} ORDER BY name LIMIT 50",
            scope.table, scope.condition
        ),
        &[],
    )
    .await?;
    if found.is_empty() {
        return Ok(format!("Du hast noch keine {label} angelegt."));
    }
    let names: Vec<&str> = found
        .iter()
        .filter_map(|row| row.get("name").and_then(Value::as_str))
        .collect();

    Ok(format!("{label} nicht gefunden. Deine {label}: {}.", names.join("; ")))
}

/// The rows of a query as JSON objects. `sql` is built from table names and server-side ids only;
/// every input goes through a text binding, which Postgres casts like PHP's PDO string parameters.
pub async fn rows(sql: String, bindings: &[String]) -> laravel::Result<Vec<Map<String, Value>>> {
    let wrapped = format!("SELECT COALESCE(json_agg(row_to_json(r)), '[]'::json) FROM ({sql}) r");
    let mut query = laravel::db::default_connection_for::<Postgres>()?.query(AssertSqlSafe(wrapped));
    for binding in bindings {
        query = query.bind(binding.clone());
    }
    let rows = query.scalar::<Value>().await?.unwrap_or_default();

    Ok(match rows {
        Value::Array(rows) => rows
            .into_iter()
            .filter_map(|row| match row {
                Value::Object(row) => Some(row),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    })
}
