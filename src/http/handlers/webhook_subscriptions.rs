//! `WebhookSubscriptionController`: a signed-in user's own outbound webhooks. New ones wait for
//! the board while `einundzwanzig.webhooks.require_approval` is on.

use laravel::config::Section;
use laravel::crypt;
use laravel::db::Json as JsonColumn;
use laravel::http::{Created, NoContent};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::changes::{WEBHOOK_RESOURCES, is_public_url};
use crate::config::services::ChangeFeedConfig;
use crate::http::requests::{input, unauthorized};
use crate::models::{Role, User, WebhookSubscription};
use crate::php::date::iso8601;
use crate::php::validate::{Rule, Validator, filled};

/// `index`: the user's subscriptions, newest first.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    let subscriptions = WebhookSubscription::query()
        .filter(WebhookSubscription::user_id.eq(user.id))
        .order_by(WebhookSubscription::created_at.desc())
        .get()
        .await?;
    let data = subscriptions
        .iter()
        .map(|subscription| SubscriptionResource::of(subscription, &user))
        .collect::<laravel::Result<Vec<_>>>()?;

    Ok(Json(json!({ "data": data })))
}

/// `store`: the secret is shown once, in this answer; it is stored encrypted under `APP_KEY`.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    feed: Section<ChangeFeedConfig>,
    request: Request,
) -> laravel::Result<Created<Value>> {
    let input = input(&request);
    validate(&input, false).await?;
    let (subscription, secret) = open(&user, &input, &feed).await?;

    let mut data = serde_json::to_value(SubscriptionResource::of(&subscription, &user)?)?;
    data["secret"] = Value::String(secret);
    Ok(Created(json!({ "data": data })))
}

/// `update`: only the fields sent change; switching a subscription back on clears an automatic
/// deactivation and its failure count, and a new URL waits for the board again.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    webhook_subscription: WebhookSubscription,
    feed: Section<ChangeFeedConfig>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    authorize(owns(&user, &webhook_subscription).await?)?;
    let input = input(&request);
    validate(&input, true).await?;

    let id = webhook_subscription.id;
    let was_disabled = webhook_subscription.disabled_at.is_some();
    let url = input.contains_key("url").then(|| text(&input, "url"));
    let reapprove = url
        .as_deref()
        .is_some_and(|url| needs_new_approval(&webhook_subscription, url, &feed));
    let mut subscription = webhook_subscription;
    let mut update = subscription.update();
    if let Some(url) = url {
        update = update.url(url);
    }
    if reapprove {
        update = update.approved_at(None::<Timestamp>);
    }
    if input.contains_key("resources") {
        update = update.resources(JsonColumn(resources(&input)));
    }
    if input.contains_key("reveal_secret") {
        update = update.reveal_secret(truthy(input.get("reveal_secret")));
    }
    if input.contains_key("active") {
        let active = truthy(input.get("active"));
        if active && was_disabled {
            update = update.disabled_at(None::<Timestamp>).consecutive_failures(0);
        }
        update = update.active(active);
    }
    update.await?;

    let fresh = WebhookSubscription::find_or_fail(id).await?;
    Ok(Json(json!({ "data": SubscriptionResource::of(&fresh, &user)? })))
}

/// `destroy`: the owner, or a super-admin, removes it.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    webhook_subscription: WebhookSubscription,
) -> laravel::Result<NoContent> {
    authorize(owns(&user, &webhook_subscription).await?)?;
    webhook_subscription.delete().await?;

    Ok(NoContent)
}

/// A new subscription with a fresh secret, which is returned in plain text this once.
pub(crate) async fn open(
    user: &User,
    input: &Map<String, Value>,
    feed: &ChangeFeedConfig,
) -> laravel::Result<(WebhookSubscription, String)> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).expect("the operating system provides randomness");
    let secret = hex::encode(bytes);
    let subscription = WebhookSubscription::create()
        .user_id(user.id)
        .url(text(input, "url"))
        .secret(crypt::encrypt_string(&secret)?)
        .reveal_secret(truthy(input.get("reveal_secret")))
        .resources(JsonColumn(resources(input)))
        .approved_at((!feed.webhooks_require_approval).then(laravel::now))
        .active(true)
        .consecutive_failures(0)
        .await?;

    Ok((subscription, secret))
}

/// Whether saving `url` sends an approved subscription back to the board: the board approved the
/// target, not the account, so another URL is a new request. The PHP app kept the approval (P8-3).
pub(crate) fn needs_new_approval(subscription: &WebhookSubscription, url: &str, feed: &ChangeFeedConfig) -> bool {
    feed.webhooks_require_approval && url != subscription.url
}

/// `WebhookSubscriptionPolicy::owns`.
async fn owns(user: &User, subscription: &WebhookSubscription) -> laravel::Result<bool> {
    Ok(subscription.user_id == user.id || user.has_role(Role::SUPER_ADMIN).await?)
}

fn authorize(allowed: bool) -> laravel::Result<()> {
    if allowed { Ok(()) } else { Err(unauthorized()) }
}

/// `WebhookSubscriptionResource`.
#[derive(Serialize)]
struct SubscriptionResource {
    id: i64,
    url: String,
    resources: Vec<String>,
    reveal_secret: bool,
    status: &'static str,
    active: bool,
    consecutive_failures: i32,
    disabled_at: Option<String>,
    created_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    secret: Option<String>,
}

impl SubscriptionResource {
    /// The secret only for its owner, and only when they asked to see it again.
    fn of(subscription: &WebhookSubscription, viewer: &User) -> laravel::Result<Self> {
        let secret = (subscription.reveal_secret && subscription.user_id == viewer.id)
            .then(|| crypt::decrypt_string(&subscription.secret))
            .transpose()?;

        Ok(Self {
            id: subscription.id,
            url: subscription.url.clone(),
            resources: subscription.resources.0.clone(),
            reveal_secret: subscription.reveal_secret,
            status: status(subscription),
            active: subscription.active,
            consecutive_failures: subscription.consecutive_failures,
            disabled_at: subscription.disabled_at.as_ref().map(iso8601),
            created_at: subscription.created_at.as_ref().map(iso8601),
            secret,
        })
    }
}

/// `WebhookSubscriptionResource::status`.
pub(crate) fn status(subscription: &WebhookSubscription) -> &'static str {
    if subscription.rejected_at.is_some() {
        "rejected"
    } else if subscription.approved_at.is_none() {
        "pending"
    } else if subscription.disabled_at.is_some() {
        "disabled"
    } else if subscription.active {
        "active"
    } else {
        "paused"
    }
}

/// `StoreWebhookSubscriptionRequest` / `UpdateWebhookSubscriptionRequest`; an update validates
/// only the fields it sends.
pub(crate) async fn validate(input: &Map<String, Value>, partial: bool) -> laravel::Result<()> {
    let mut validator = Validator::new(input);
    let applies = |field: &str| !partial || input.contains_key(field);

    if applies("url") {
        validator
            .check("url", &[Rule::Required, Rule::String, Rule::Max(2048)])
            .await?;
        if let Some(message) = public_https_url(input.get("url")).await {
            validator.add("url", message);
        }
    }
    if applies("resources") {
        validator
            .check("resources", &[Rule::Required, Rule::Array, Rule::Min(1)])
            .await?;
    }
    if let Some(Value::Array(items)) = input.get("resources") {
        for index in 0..items.len() {
            validator
                .check(
                    &format!("resources.{index}"),
                    &[Rule::String, Rule::In(&WEBHOOK_RESOURCES)],
                )
                .await?;
        }
    }
    if partial {
        validator.check("active", &[Rule::Sometimes, Rule::Boolean]).await?;
    }
    validator
        .check("reveal_secret", &[Rule::Sometimes, Rule::Boolean])
        .await?;

    validator.finish()
}

/// The `PublicHttpsUrl` rule. Laravel stops a field at a failed `required`, so it runs only on a
/// filled value. `url` has no translated attribute name, so `:attribute` reads "url".
async fn public_https_url(value: Option<&Value>) -> Option<String> {
    if !filled(value) {
        return None;
    }
    let message = match value.and_then(Value::as_str).filter(|url| valid_url(url)) {
        None => "The :attribute must be a valid URL.",
        Some(url) if !url.starts_with("https://") => "The :attribute must use https.",
        Some(url) if is_public_url(url).await => return None,
        Some(_) => "The :attribute must resolve to a public, routable address.",
    };

    Some(message.replace(":attribute", "url"))
}

/// An approximation of PHP's `FILTER_VALIDATE_URL`: a scheme and a host.
fn valid_url(url: &str) -> bool {
    laravel::http::client::reqwest::Url::parse(url).is_ok_and(|parsed| parsed.has_host())
}

pub(crate) fn text(input: &Map<String, Value>, key: &str) -> String {
    input.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
}

pub(crate) fn resources(input: &Map<String, Value>) -> Vec<String> {
    match input.get("resources") {
        Some(Value::Array(items)) => items.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
        _ => Vec::new(),
    }
}

/// `$request->boolean()`: PHP's `FILTER_VALIDATE_BOOLEAN`.
pub(crate) fn truthy(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_i64() == Some(1),
        Some(Value::String(text)) => matches!(text.to_lowercase().as_str(), "1" | "true" | "on" | "yes"),
        _ => false,
    }
}
