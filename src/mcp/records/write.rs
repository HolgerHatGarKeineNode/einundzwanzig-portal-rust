//! `$record->forceFill($attributes)->save()` on any model: the attribute casts on the way in, the
//! model listeners of the PHP app (`saving`, `creating`, `created`, `updated`, `saved`), the
//! timestamps, and only the dirty columns written.

use laravel::db::sqlx::postgres::PgDatabaseError;
use laravel::db::sqlx::{self, AssertSqlSafe, Postgres};
use laravel::str::Str;
use serde_json::{Map, Value};

use super::{Column, Model, Row, binding, cast_for_array, parameter, quote};
use crate::changes::Action;
use crate::models::{City, Course, CourseEvent, Lecturer, Meetup, MeetupEvent, User};
use crate::php::cast::{string_or_array, truthy};

/// The backed enums among the casts, with their backing values.
const ENUMS: [(&str, &[&str]); 2] = [
    (
        "App\\Enums\\RecurrenceType",
        &["daily", "weekly", "monthly", "yearly", "custom"],
    ),
    (
        "App\\Enums\\SelfHostedServiceType",
        &[
            "alby",
            "btcpay_server",
            "electrum_fulcrum_server",
            "lnbits_server",
            "mempool",
            "nostr_blossom_server",
            "nostr_client",
            "nostr_relay_server",
            "pkarr_dns_server",
            "other",
        ],
    ),
];

/// A model key with its label fields, its prose fields and the ones that stay `""` when blank.
type Normalised = (
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
    &'static [&'static str],
);

/// `NormalizesText` of each model.
const NORMALISED: [Normalised; 4] = [
    ("course", &["name"], &["description"], &["name"]),
    ("lecturer", &["name", "subtitle"], &["intro", "description"], &["name"]),
    ("meetup", &["name"], &["intro"], &["name"]),
    ("meetup-event", &["title", "location"], &["description"], &[]),
];

const TRANSLATABLE: [&str; 3] = ["name", "slug", "description"];

/// Why a save failed.
pub enum SaveError {
    /// An exception inside `forceFill()->save()`, which the tool reports with its message.
    Thrown(String),
    Failed(laravel::Error),
}

impl From<laravel::Error> for SaveError {
    fn from(error: laravel::Error) -> Self {
        Self::Failed(error)
    }
}

/// The model's attributes during the save, and those it was read with.
struct Record<'m> {
    model: &'m Model,
    columns: Vec<Column>,
    attributes: Row,
    original: Row,
    /// A user's `email` and `public_key` before the save encrypted them.
    plaintext: Vec<(&'static str, Option<String>)>,
    /// The `name` as sent, which a new record's slug is made from.
    sent_name: Option<String>,
}

/// Fills and saves a new record (`existing` is `None`) or a stored one, and returns its key.
pub async fn save(
    model: &Model,
    existing: Option<Row>,
    fill: &Map<String, Value>,
    user: &User,
) -> Result<Value, SaveError> {
    let exists = existing.is_some();
    let original = existing.unwrap_or_default();
    let mut record = Record {
        model,
        columns: super::columns(&model.table).await?,
        attributes: original.clone(),
        original,
        plaintext: Vec::new(),
        sent_name: None,
    };
    for (key, value) in fill {
        record.set(key, value.clone())?;
    }

    record.saving().await?;
    let key = if exists {
        let key = record.original.get(&model.primary_key).cloned().unwrap_or(Value::Null);
        if !record.dirty().is_empty() {
            record.touch(false)?;
            record.update(&key).await?;
            record.updated(user).await?;
        }
        key
    } else {
        record.creating(user).await?;
        record.touch(true)?;
        let key = record.insert().await?;
        record.attributes.insert(model.primary_key.clone(), key.clone());
        record.created(user).await?;
        key
    };
    record.saved(user, &key).await?;

    Ok(key)
}

impl Record<'_> {
    fn column(&self, name: &str) -> Option<&Column> {
        self.columns.iter().find(|column| column.name == name)
    }

    /// `getAttribute`: the attribute with its cast applied.
    fn get(&self, key: &str) -> Result<Value, SaveError> {
        let value = self.attributes.get(key).cloned().unwrap_or(Value::Null);
        if value.is_null() {
            return Ok(value);
        }
        match self.model.cast(key) {
            Some(cast) => Ok(cast_for_array(cast, value)?),
            None => Ok(value),
        }
    }

    /// `setAttribute` under `forceFill`.
    fn set(&mut self, key: &str, value: Value) -> Result<(), SaveError> {
        if self.model.key == "tag" && TRANSLATABLE.contains(&key) {
            return self.set_translatable(key, value);
        }
        let stored = if self.model.is_date(key) {
            if !truthy(&value) {
                value
            } else {
                Value::String(as_date_time(&value)?)
            }
        } else if let Some((class, cases)) = self
            .model
            .cast(key)
            .and_then(|cast| ENUMS.iter().find(|(class, _)| *class == cast))
        {
            match &value {
                Value::Null => Value::Null,
                Value::Array(_) | Value::Object(_) => {
                    return Err(SaveError::Thrown(format!(
                        "{class}::from(): Argument #1 ($value) must be of type string|int, array given"
                    )));
                }
                scalar => {
                    let text = string_or_array(scalar);
                    if !cases.contains(&text.as_str()) {
                        return Err(SaveError::Thrown(format!(
                            "\"{text}\" is not a valid backing value for enum {class}"
                        )));
                    }
                    Value::String(text)
                }
            }
        } else if matches!(self.model.cast(key), Some("array" | "json" | "object" | "collection")) && !value.is_null() {
            Value::String(crate::php::json::encode_escaped(&value))
        } else {
            value
        };
        self.attributes.insert(key.to_owned(), stored);

        Ok(())
    }

    /// spatie/laravel-translatable's `setAttribute`: a map replaces the translations it names, any
    /// other value is the translation in the app locale.
    fn set_translatable(&mut self, key: &str, value: Value) -> Result<(), SaveError> {
        match value {
            Value::Object(map) => {
                for (locale, translation) in map {
                    self.set_translation(key, &locale, translation);
                }
            }
            Value::Array(list) if list.is_empty() => {
                self.attributes.insert(key.to_owned(), Value::String("[]".to_owned()));
            }
            value => {
                let locale = crate::localization::locale();
                self.set_translation(key, &locale, value);
            }
        }

        Ok(())
    }

    /// `getTranslations($key)`: the stored translations without the blank ones.
    fn translations(&self, key: &str) -> Map<String, Value> {
        let decoded = match self.attributes.get(key) {
            Some(Value::String(json)) => serde_json::from_str::<Value>(json).unwrap_or(Value::Null),
            _ => Value::Null,
        };
        match decoded {
            Value::Object(map) => map
                .into_iter()
                .filter(|(_, value)| !value.is_null() && value.as_str() != Some(""))
                .collect(),
            _ => Map::new(),
        }
    }

    fn set_translation(&mut self, key: &str, locale: &str, value: Value) {
        let mut translations = self.translations(key);
        translations.insert(locale.to_owned(), value);
        self.attributes
            .insert(key.to_owned(), Value::String(crate::php::json::encode(&translations)));
    }

    /// The `saving` listeners.
    async fn saving(&mut self) -> Result<(), SaveError> {
        if let Some((_, labels, prose, required)) = NORMALISED.iter().find(|(key, ..)| *key == self.model.key) {
            for (fields, collapse) in [(*labels, true), (*prose, false)] {
                for field in fields {
                    let Some(Value::String(value)) = self.attributes.get(*field) else {
                        continue;
                    };
                    if *field == "name" {
                        self.sent_name = Some(value.clone());
                    }
                    let clean = if collapse {
                        value.squish()
                    } else {
                        crate::php::trim(value).to_owned()
                    };
                    if clean != *value {
                        let nullable = !required.contains(field);
                        let stored = if clean.is_empty() && nullable {
                            Value::Null
                        } else {
                            Value::String(clean)
                        };
                        self.attributes.insert((*field).to_owned(), stored);
                    }
                }
            }
        }
        match self.model.key.as_str() {
            "meetup-event" => self.saving_meetup_event()?,
            "tag" => self.saving_tag(),
            "user" => self.encrypt_user().await?,
            _ => {}
        }

        Ok(())
    }

    /// `MeetupEvent::booted`: the links and their first URL kept together, and a change between
    /// cancelled and not a new calendar revision.
    fn saving_meetup_event(&mut self) -> Result<(), SaveError> {
        let links_dirty = self.is_dirty("links");
        if links_dirty && self.get("links")?.is_null() {
            let stored = self.original.get("links").cloned().unwrap_or(Value::Null);
            self.attributes.insert("links".to_owned(), stored);
        } else if links_dirty {
            let links = crate::models::normalise_links(&self.get("links")?);
            self.set_links(links)?;
        } else if self.is_dirty("link") {
            let link = self.get("link")?;
            let url = (!link.is_null()).then(|| string_or_array(&link));
            let links = crate::models::with_first_link(&self.get("links")?, url.as_deref());
            self.set_links(links)?;
        }

        if self.is_dirty("cancelled_at") {
            let was_cancelled = !self.original.get("cancelled_at").unwrap_or(&Value::Null).is_null();
            let is_cancelled = !self.get("cancelled_at")?.is_null();
            if was_cancelled != is_cancelled {
                let offset = crate::php::cast::int(&self.get("calendar_sequence_offset")?);
                self.set("calendar_sequence_offset", Value::from(offset + 1))?;
            }
        }

        Ok(())
    }

    fn set_links(&mut self, links: Value) -> Result<(), SaveError> {
        let first = links
            .get(0)
            .and_then(|entry| entry.get("url"))
            .cloned()
            .unwrap_or(Value::Null);
        self.set("links", links)?;
        self.set("link", first)
    }

    /// `Tag::bootHasSlug`: a slug for each locale the name has, unless one is already set.
    fn saving_tag(&mut self) {
        let names = self.translations("name");
        let slugs = self.translations("slug");
        for (locale, name) in names {
            let filled = slugs
                .get(&locale)
                .is_some_and(|slug| !string_or_array(slug).trim().is_empty());
            if !filled {
                let slug = crate::php::slug::english(&string_or_array(&name));
                self.set_translation("slug", &locale, Value::String(slug));
            }
        }
    }

    /// spatie/laravel-ciphersweet's `saving` listener: `email` and `public_key` encrypted.
    async fn encrypt_user(&mut self) -> Result<(), SaveError> {
        let ciphersweet = laravel::resolve::<crate::ciphersweet::CipherSweet>().await?;
        for field in ["email", "public_key"] {
            let plaintext = match self.attributes.get(field) {
                Some(Value::Null) | None => None,
                Some(value) => Some(string_or_array(value)),
            };
            if let Some(plaintext) = &plaintext {
                let ciphertext = ciphersweet.field("users", field).encrypt(plaintext);
                let ciphertext = ciphertext.map_err(|error| SaveError::Thrown(error.to_string()))?;
                self.attributes.insert(field.to_owned(), Value::String(ciphertext));
            }
            self.plaintext.push((field, plaintext));
        }

        Ok(())
    }

    /// The `creating` listeners, in the order the model's traits boot.
    async fn creating(&mut self, user: &User) -> Result<(), SaveError> {
        if self.model.uses("HasSlug") && self.model.key != "tag" {
            self.generate_slug().await?;
        }
        if (self.model.uses("SetsCreatedBy") && !truthy(self.attributes.get("created_by").unwrap_or(&Value::Null)))
            || (self.model.key == "self-hosted-service" && self.attributes.get("created_by").is_none_or(Value::is_null))
        {
            self.attributes.insert("created_by".to_owned(), Value::from(user.id));
        }
        if matches!(self.model.key.as_str(), "library-item" | "tag") {
            let table = quote(&self.model.table);
            let highest = crate::mcp::tools::rows(format!("select max(\"order_column\") as highest from {table}"), &[])
                .await?
                .into_iter()
                .next()
                .and_then(|row| row.get("highest").and_then(Value::as_i64))
                .unwrap_or(0);
            self.attributes
                .insert("order_column".to_owned(), Value::from(highest + 1));
        }

        Ok(())
    }

    /// spatie/laravel-sluggable on create: a custom slug slugged, else the slug of the source,
    /// made unique within the table.
    async fn generate_slug(&mut self) -> Result<(), SaveError> {
        let custom = self
            .attributes
            .get("slug")
            .filter(|slug| !slug.is_null() && slug.as_str() != Some(""));
        let source = match custom {
            Some(slug) => string_or_array(slug),
            None if self.model.key == "city" => {
                let country = code_of("countries", &self.get("country_id")?).await?;
                let region = code_of("regions", &self.get("region_id")?).await?;
                let name = Some(string_or_array(&self.get("name")?));
                [country, region, name]
                    .into_iter()
                    .flatten()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ")
            }
            // The PHP app's normalisation of the name, so a slug stays what it was for the same input.
            None => match &self.sent_name {
                Some(name) => crate::php::label(name),
                None => string_or_array(&self.get("name")?),
            },
        };
        let table = quote(&self.model.table);
        let slug = crate::php::slug::unique(&source, |slug| {
            let sql = format!("select 1 as found from {table} where \"slug\" = $1 limit 1");
            async move { Ok(!crate::mcp::tools::rows(sql, &[slug]).await?.is_empty()) }
        })
        .await?;
        self.attributes.insert("slug".to_owned(), Value::String(slug));

        Ok(())
    }

    /// `updateTimestamps`: `updated_at`, and `created_at` on a create, unless set explicitly.
    fn touch(&mut self, creating: bool) -> Result<(), SaveError> {
        if !self.model.timestamps {
            return Ok(());
        }
        let now = crate::php::date::sql(&crate::php::date::stored_now()?);
        if !self.is_dirty("updated_at") {
            self.attributes
                .insert("updated_at".to_owned(), Value::String(now.clone()));
        }
        if creating && !self.is_dirty("created_at") {
            self.attributes.insert("created_at".to_owned(), Value::String(now));
        }

        Ok(())
    }

    fn is_dirty(&self, key: &str) -> bool {
        self.attributes.contains_key(key) && !self.original_is_equivalent(key)
    }

    /// `getDirty()`: the attributes whose value differs from the stored one.
    fn dirty(&self) -> Vec<String> {
        self.attributes
            .keys()
            .filter(|key| !self.original_is_equivalent(key))
            .cloned()
            .collect()
    }

    /// `originalIsEquivalent`.
    fn original_is_equivalent(&self, key: &str) -> bool {
        let Some(original) = self.original.get(key) else {
            return false;
        };
        let current = self.attributes.get(key).unwrap_or(&Value::Null);
        if identical(current, original) {
            return true;
        }
        if current.is_null() {
            return false;
        }
        if self.model.is_date(key) {
            return match (as_date_time(current), as_date_time(original)) {
                (Ok(current), Ok(original)) => current == original,
                _ => false,
            };
        }
        match self.model.cast(key) {
            Some("real" | "float" | "double") => {
                !original.is_null() && (super::float(current) - super::float(original)).abs() < f64::EPSILON * 4.0
            }
            Some(cast) if is_primitive(cast) => match (
                cast_for_array(cast, current.clone()),
                cast_for_array(cast, original.clone()),
            ) {
                (Ok(current), Ok(original)) => identical(&current, &original),
                _ => false,
            },
            Some(cast) if ENUMS.iter().any(|(class, _)| *class == cast) => {
                string_or_array(current) == string_or_array(original)
            }
            _ => is_numeric(current) && is_numeric(original) && string_or_array(current) == string_or_array(original),
        }
    }

    /// The columns and bindings of the dirty attributes, and the SQL of their parameters.
    fn dirty_bindings(&self, columns: &[String]) -> Result<(Vec<String>, Vec<Option<String>>), SaveError> {
        let mut parameters = Vec::with_capacity(columns.len());
        let mut bindings = Vec::with_capacity(columns.len());
        for (index, column) in columns.iter().enumerate() {
            let value = self.attributes.get(column).unwrap_or(&Value::Null);
            bindings.push(binding(value).map_err(|message| SaveError::Thrown(message.to_owned()))?);
            parameters.push(parameter(index + 1, self.column(column)));
        }

        Ok((parameters, bindings))
    }

    /// `insert into ... returning "id"`.
    async fn insert(&self) -> Result<Value, SaveError> {
        let columns: Vec<String> = self.attributes.keys().cloned().collect();
        let (parameters, bindings) = self.dirty_bindings(&columns)?;
        let table = quote(&self.model.table);
        let returning = quote(&self.model.primary_key);
        let (sql, logged) = if columns.is_empty() {
            let sql = format!("insert into {table} default values returning {returning}");
            (sql.clone(), sql)
        } else {
            let names: Vec<String> = columns.iter().map(|column| quote(column)).collect();
            let placeholders = vec!["?"; columns.len()].join(", ");
            (
                format!(
                    "insert into {table} ({}) values ({}) returning {returning}",
                    names.join(", "),
                    parameters.join(", ")
                ),
                format!(
                    "insert into {table} ({}) values ({placeholders}) returning {returning}",
                    names.join(", ")
                ),
            )
        };
        let mut query = laravel::db::default_connection_for::<Postgres>()?.query(AssertSqlSafe(format!(
            "with r as ({sql}) select row_to_json(r)->{} from r",
            literal(&self.model.primary_key)
        )));
        for binding in &bindings {
            query = query.bind(binding.clone());
        }

        match query.scalar::<Value>().await {
            Ok(key) => Ok(key.unwrap_or(Value::Null)),
            Err(error) => Err(self.query_exception(error, &logged, &columns, &bindings).await),
        }
    }

    /// `update ... set <dirty> where "id" = ?`.
    async fn update(&self, key: &Value) -> Result<(), SaveError> {
        let columns = self.dirty();
        let (parameters, mut bindings) = self.dirty_bindings(&columns)?;
        let table = quote(&self.model.table);
        let assignments: Vec<String> = columns
            .iter()
            .zip(&parameters)
            .map(|(column, parameter)| format!("{} = {parameter}", quote(column)))
            .collect();
        let logged_assignments: Vec<String> = columns.iter().map(|column| format!("{} = ?", quote(column))).collect();
        let primary = quote(&self.model.primary_key);
        let key_parameter = parameter(columns.len() + 1, self.column(&self.model.primary_key));
        bindings.push(binding(key).map_err(|message| SaveError::Thrown(message.to_owned()))?);
        let sql = format!(
            "update {table} set {} where {primary} = {key_parameter}",
            assignments.join(", ")
        );
        let logged = format!(
            "update {table} set {} where {primary} = ?",
            logged_assignments.join(", ")
        );

        let mut query = laravel::db::default_connection_for::<Postgres>()?.query(AssertSqlSafe(sql));
        for binding in &bindings {
            query = query.bind(binding.clone());
        }
        match query.update().await {
            Ok(_) => Ok(()),
            Err(error) => {
                let mut parameters = columns;
                parameters.push(self.model.primary_key.clone());
                Err(self.query_exception(error, &logged, &parameters, &bindings).await)
            }
        }
    }

    /// Laravel's `QueryException` message: PDO's text, then the connection and the SQL with its
    /// bindings in place of the placeholders. `columns` are the columns the bindings go to.
    async fn query_exception(
        &self,
        error: laravel::Error,
        sql: &str,
        columns: &[String],
        bindings: &[Option<String>],
    ) -> SaveError {
        let Some(postgres) = postgres_error(&error) else {
            return SaveError::Failed(error);
        };
        let mut message = format!(
            "SQLSTATE[{}]: {}: 7 ERROR:  {}",
            postgres.code(),
            condition_name(postgres.code()),
            postgres.message()
        );
        if let Some(detail) = postgres.detail() {
            message.push_str(&format!("\nDETAIL:  {detail}"));
        }
        if let Some(hint) = postgres.hint() {
            message.push_str(&format!("\nHINT:  {hint}"));
        }
        if let Some(index) = self.unconvertible_parameter(postgres, columns, bindings).await {
            message.push_str(&format!("\nCONTEXT:  unnamed portal parameter ${index} = '...'"));
        }
        let mut replaced = String::with_capacity(sql.len());
        let mut values = bindings.iter();
        for part in sql.split_inclusive('?') {
            match part.strip_suffix('?') {
                Some(head) => {
                    replaced.push_str(head);
                    match values.next() {
                        Some(value) => replaced.push_str(value.as_deref().unwrap_or_default()),
                        None => replaced.push('?'),
                    }
                }
                None => replaced.push_str(part),
            }
        }

        SaveError::Thrown(format!(
            "{message} (Connection: pgsql{}, SQL: {replaced})",
            connection_details()
        ))
    }

    /// The 1-based parameter whose conversion raised `failure`. PDO leaves its parameters untyped,
    /// so Postgres converts each to its column's type at Bind and names the one that failed; ours
    /// are text cast in the SQL, which fails the same way but without saying where.
    async fn unconvertible_parameter(
        &self,
        failure: &PgDatabaseError,
        columns: &[String],
        bindings: &[Option<String>],
    ) -> Option<usize> {
        if !failure.code().starts_with("22") {
            return None;
        }
        let connection = laravel::db::default_connection_for::<Postgres>().ok()?;
        for (index, (column, binding)) in columns.iter().zip(bindings).enumerate() {
            let (Some(column), Some(value)) = (self.column(column), binding) else {
                continue;
            };
            let probe = connection
                .query(AssertSqlSafe(format!("select CAST($1 AS {})::text", column.base_type)))
                .bind(value.clone())
                .scalar::<Option<String>>()
                .await;
            let Err(error) = probe else { continue };
            let refused = postgres_error(&error)
                .is_some_and(|probe| probe.code() == failure.code() && probe.message() == failure.message());
            return refused.then_some(index + 1);
        }

        None
    }

    /// The `created` listeners: the creator leads a new meetup, and the observed models record
    /// the change.
    async fn created(&self, user: &User) -> Result<(), SaveError> {
        let id = crate::php::cast::int(self.attributes.get(&self.model.primary_key).unwrap_or(&Value::Null));
        if self.model.key == "meetup"
            && let Some(meetup) = Meetup::find(id).await?
            && meetup.created_by.is_some()
        {
            meetup.add_creator_as_leader().await?;
        }

        record_change(&self.model.key, id, Action::Created, user).await
    }

    async fn updated(&self, user: &User) -> Result<(), SaveError> {
        let id = crate::php::cast::int(self.original.get(&self.model.primary_key).unwrap_or(&Value::Null));

        record_change(&self.model.key, id, Action::Updated, user).await
    }

    /// The `saved` listeners: a meetup event recalculates its meetup's activity, a user's blind
    /// indexes follow the plaintext.
    async fn saved(&self, user: &User, key: &Value) -> Result<(), SaveError> {
        let id = crate::php::cast::int(key);
        match self.model.key.as_str() {
            "meetup-event" => {
                if let Some(event) = MeetupEvent::find(id).await? {
                    crate::http::handlers::meetup_events::recalculate_meetup(event.meetup_id, Some(user.id)).await?;
                }
            }
            "user" => {
                if let Some(stored) = User::find(id).await? {
                    for (field, plaintext) in &self.plaintext {
                        let index = format!("{field}_index");
                        stored.save_blind_index(field, &index, plaintext.as_deref()).await?;
                    }
                }
            }
            _ => {}
        }

        Ok(())
    }
}

/// The `code` of a city's country or region, as `$city->country?->code` reads it.
async fn code_of(table: &str, id: &Value) -> laravel::Result<Option<String>> {
    Ok(super::partial(table, &["code"], Some(id))
        .await?
        .get("code")
        .map(string_or_array))
}

/// `ApiChangeObserver`: the six models whose writes the change feed and the webhooks carry.
async fn record_change(key: &str, id: i64, action: Action, user: &User) -> Result<(), SaveError> {
    let actor = Some(user.id);
    match key {
        "city" => {
            if let Some(city) = City::find(id).await? {
                crate::changes::city(&city, action, actor).await?;
            }
        }
        "course" => {
            if let Some(course) = Course::find(id).await? {
                crate::changes::course(&course, action, actor).await?;
            }
        }
        "course-event" => {
            if let Some(event) = CourseEvent::find(id).await? {
                crate::changes::course_event(&event, action, actor).await?;
            }
        }
        "lecturer" => {
            if let Some(lecturer) = Lecturer::find(id).await? {
                crate::changes::lecturer(&lecturer, action, actor).await?;
            }
        }
        "meetup" => {
            if let Some(meetup) = Meetup::find(id).await? {
                crate::changes::meetup(&meetup, action, actor).await?;
            }
        }
        "meetup-event" => {
            if let Some(event) = MeetupEvent::find(id).await? {
                crate::changes::meetup_event(&event, action, actor, None).await?;
            }
        }
        _ => {}
    }

    Ok(())
}

/// The Postgres error behind a failed query, if the database raised it.
fn postgres_error(error: &laravel::Error) -> Option<&PgDatabaseError> {
    match error.downcast_ref::<sqlx::Error>()? {
        sqlx::Error::Database(database) => database.try_downcast_ref::<PgDatabaseError>(),
        _ => None,
    }
}

/// PDO's names of the SQLSTATEs a write can raise.
fn condition_name(code: &str) -> &'static str {
    match code {
        "22001" => "String data, right truncated",
        "22003" => "Numeric value out of range",
        "22007" => "Invalid datetime format",
        "22008" => "Datetime field overflow",
        "22P02" => "Invalid text representation",
        "23502" => "Not null violation",
        "23503" => "Foreign key violation",
        "23505" => "Unique violation",
        "23514" => "Check violation",
        "42703" => "Undefined column",
        "42804" => "Datatype mismatch",
        "42883" => "Undefined function",
        _ => "<<Unknown error>>",
    }
}

/// `formatConnectionDetails`: host, port and database of the connection.
fn connection_details() -> String {
    let url = std::env::var("DATABASE_URL").unwrap_or_default();
    let rest = url.split_once("://").map_or(url.as_str(), |(_, rest)| rest);
    let rest = rest.rsplit_once('@').map_or(rest, |(_, rest)| rest);
    let (address, database) = rest.split_once('/').unwrap_or((rest, ""));
    let database = database.split('?').next().unwrap_or_default();
    let (host, port) = address.rsplit_once(':').unwrap_or((address, "5432"));

    format!(", Host: {host}, Port: {port}, Database: {database}")
}

/// `fromDateTime(asDateTime($value))`: the `Y-m-d H:i:s` Eloquent stores.
fn as_date_time(value: &Value) -> Result<String, SaveError> {
    if let Value::Number(number) = value {
        let seconds = number.as_f64().unwrap_or_default() as i64;
        let timestamp = laravel::time::Timestamp::from_second(seconds).map_err(laravel::Error::from)?;
        return Ok(crate::php::date::sql(&timestamp));
    }
    let text = string_or_array(value);
    if let Ok(seconds) = text.parse::<i64>() {
        let timestamp = laravel::time::Timestamp::from_second(seconds).map_err(laravel::Error::from)?;
        return Ok(crate::php::date::sql(&timestamp));
    }
    match crate::php::date::parse(&text) {
        Some(date) => Ok(date.strftime("%Y-%m-%d %H:%M:%S").to_string()),
        None => {
            let first = text.chars().next().map(String::from).unwrap_or_default();
            Err(SaveError::Thrown(format!(
                "Could not parse '{text}': Failed to parse time string ({text}) at position 0 ({first}): The timezone could not be found in the database"
            )))
        }
    }
}

/// A string as a SQL literal.
fn literal(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// PHP's `===` on scalars, and on arrays key by key in order.
fn identical(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(left), Value::Number(right)) => {
            left.is_f64() == right.is_f64() && left.as_f64() == right.as_f64() && left.as_i64() == right.as_i64()
        }
        (Value::Object(left), Value::Object(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .zip(right)
                    .all(|((left_key, left), (right_key, right))| left_key == right_key && identical(left, right))
        }
        (Value::Array(left), Value::Array(right)) => {
            left.len() == right.len() && left.iter().zip(right).all(|(left, right)| identical(left, right))
        }
        (left, right) => left == right,
    }
}

/// PHP's `is_numeric`.
fn is_numeric(value: &Value) -> bool {
    match value {
        Value::Number(_) => true,
        Value::String(text) => {
            let text = text.trim_start_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);
            let text = text.trim_end_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);
            !text.is_empty()
                && text.parse::<f64>().is_ok_and(f64::is_finite)
                && !text.contains(['x', 'X', '_'])
                && !text.eq_ignore_ascii_case("inf")
                && !text.eq_ignore_ascii_case("nan")
        }
        _ => false,
    }
}

/// `$primitiveCastTypes`, the casts `originalIsEquivalent` compares after casting.
fn is_primitive(cast: &str) -> bool {
    matches!(
        cast,
        "array"
            | "bool"
            | "boolean"
            | "collection"
            | "custom_datetime"
            | "date"
            | "datetime"
            | "decimal"
            | "double"
            | "encrypted"
            | "float"
            | "immutable_date"
            | "immutable_datetime"
            | "immutable_custom_datetime"
            | "int"
            | "integer"
            | "json"
            | "object"
            | "real"
            | "string"
            | "timestamp"
    ) || cast.starts_with("decimal:")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn identical_tells_int_from_float_and_string() {
        assert!(identical(&json!(5), &json!(5)));
        assert!(!identical(&json!(5), &json!(5.0)));
        assert!(!identical(&json!("5"), &json!(5)));
    }
}
