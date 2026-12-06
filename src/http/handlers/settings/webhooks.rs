//! `settings.webhooks`: the user's own outbound webhooks, as the API manages them.

use laravel::config::Section;
use laravel::crypt;
use laravel::db::Json as JsonColumn;
use laravel::inertia::{self, Page};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use super::{SettingsNav, settings_url};
use crate::changes::WEBHOOK_RESOURCES;
use crate::config::services::ChangeFeedConfig;
use crate::http::handlers::pages::docs::webhooks::CONTACT_NPUB;
use crate::http::handlers::webhook_subscriptions::{needs_new_approval, open, resources, status, text, validate};
use crate::http::pages::{Seo, Visit, seo};
use crate::http::requests::input;
use crate::localization::trans;
use crate::models::{User, WebhookSubscription};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Webhooks {
    seo: Seo,
    nav: SettingsNav,
    subscriptions: Vec<SubscriptionRow>,
    allowed_resources: Vec<&'static str>,
    store_url: String,
    contact_npub: Option<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SubscriptionRow {
    id: i64,
    url: String,
    resources: Vec<String>,
    reveal_secret: bool,
    status: &'static str,
    active: bool,
    secret: Option<String>,
    update_url: String,
    activity_url: String,
}

/// The user's subscriptions, newest first.
pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Page> {
    let visit = Visit::of(&request).await?;
    let store_url = settings_url(&visit, "webhooks");
    let subscriptions = WebhookSubscription::query()
        .filter(WebhookSubscription::user_id.eq(user.id))
        .order_by(WebhookSubscription::created_at.desc())
        .get()
        .await?
        .into_iter()
        .map(|subscription| {
            let update_url = format!("{store_url}/{}", subscription.id);
            Ok(SubscriptionRow {
                secret: subscription
                    .reveal_secret
                    .then(|| crypt::decrypt_string(&subscription.secret))
                    .transpose()?,
                activity_url: format!("{update_url}/activity"),
                update_url,
                id: subscription.id,
                status: status(&subscription),
                url: subscription.url,
                resources: subscription.resources.0,
                reveal_secret: subscription.reveal_secret,
                active: subscription.active,
            })
        })
        .collect::<laravel::Result<Vec<_>>>()?;

    Ok(inertia::render(
        "Settings/Webhooks",
        Webhooks {
            seo: Seo::new(&visit, seo::SETTINGS_WEBHOOKS).await?,
            nav: SettingsNav::of(&visit),
            subscriptions,
            allowed_resources: WEBHOOK_RESOURCES.to_vec(),
            store_url,
            contact_npub: Some(CONTACT_NPUB),
        },
    ))
}

/// `createSubscription`: the plain secret is flashed once.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    feed: Section<ChangeFeedConfig>,
    request: Request,
) -> laravel::Result<Redirect> {
    let input = input(&request);
    validate(&input, false).await?;
    let (_, secret) = open(&user, &input, &feed).await?;
    inertia::flash("plainTextSecret", secret)?;

    Ok(Redirect::back())
}

/// `save`: URL, resources and whether the secret stays readable; a new URL waits for the board again.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params((_country, id)): Params<(String, i64)>,
    feed: Section<ChangeFeedConfig>,
    request: Request,
) -> laravel::Result<Redirect> {
    let mut subscription = own(&user, id).await?;
    let input = input(&request);
    validate(&input, false).await?;
    let url = text(&input, "url");
    let reapprove = needs_new_approval(&subscription, &url, &feed);
    let mut update = subscription
        .update()
        .url(url)
        .resources(JsonColumn(resources(&input)))
        .reveal_secret(crate::php::cast::boolean(input.get("reveal_secret")));
    if reapprove {
        update = update.approved_at(None::<Timestamp>);
    }
    update.await?;

    Ok(Redirect::back().with("status", trans("Webhook aktualisiert.").await?))
}

/// `deleteSubscription`.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params((_country, id)): Params<(String, i64)>,
) -> laravel::Result<Redirect> {
    own(&user, id).await?.delete().await?;

    Ok(Redirect::back().with("status", trans("Webhook gelöscht.").await?))
}

/// `toggleActive`: resuming clears an automatic deactivation and its failure count.
pub mod activity {
    use super::*;

    pub async fn update(
        Authenticated(user): Authenticated<User>,
        Params((_country, id)): Params<(String, i64)>,
    ) -> laravel::Result<Redirect> {
        let mut subscription = own(&user, id).await?;
        let active = !subscription.active;
        let resumes_disabled = active && subscription.disabled_at.is_some();
        let mut update = subscription.update().active(active);
        if resumes_disabled {
            update = update.disabled_at(None::<Timestamp>).consecutive_failures(0);
        }
        update.await?;

        Ok(Redirect::back())
    }
}

/// `ownSubscriptionOrFail`: another user's subscription is not found.
async fn own(user: &User, id: i64) -> laravel::Result<WebhookSubscription> {
    WebhookSubscription::query()
        .filter(WebhookSubscription::user_id.eq(user.id) & WebhookSubscription::id.eq(id))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))
}
