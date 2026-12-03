//! `admin.webhooks`: the board approves, rejects and withdraws webhook subscriptions. The Livewire
//! actions are sub-resources of a subscription: its approval and its rejection.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::board;
use crate::http::pages::{LocalMoment, Seo, Visit, existing_country, seo};
use crate::http::url;
use crate::localization::trans;
use crate::models::{User, WebhookSubscription};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: i64,
    url: String,
    owner: String,
    resources: Vec<String>,
    requested_at: Option<LocalMoment>,
    blocked: Option<Block>,
    approval_url: String,
    rejection_url: String,
}

/// `stillBlocked`: why an approved subscription receives nothing.
#[derive(Serialize)]
struct Block {
    label: String,
    explanation: String,
    color: &'static str,
}

pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Page> {
    let base = base_url(&request).await?;
    board_only(&user)?;

    let pending = WebhookSubscription::query()
        .filter(WebhookSubscription::approved_at.is_null() & WebhookSubscription::rejected_at.is_null())
        .with(WebhookSubscription::user)
        .order_by(WebhookSubscription::created_at)
        .get()
        .await?;
    let approved = WebhookSubscription::query()
        .filter(WebhookSubscription::approved_at.is_not_null())
        .with(WebhookSubscription::user)
        .order_by(WebhookSubscription::approved_at.desc())
        .get()
        .await?;
    let mut approved_rows = Vec::with_capacity(approved.len());
    for subscription in &approved {
        approved_rows.push(Row {
            blocked: still_blocked(subscription).await?,
            ..row(subscription, &base)
        });
    }
    let visit = Visit::of(&request).await?;

    Ok(inertia::render(
        "Admin/Webhooks",
        props! {
            seo => Seo::new(&visit, seo::DEFAULT).await?,
            pending => pending.iter().map(|subscription| row(subscription, &base)).collect::<Vec<_>>(),
            approved => approved_rows,
        },
    ))
}

/// `approve()` and `revoke()`.
pub mod approval {
    use super::*;

    /// Approving also lifts an earlier rejection.
    pub async fn store(
        Authenticated(user): Authenticated<User>,
        webhook_subscription: WebhookSubscription,
        request: Request,
    ) -> laravel::Result<Redirect> {
        let base = base_url(&request).await?;
        board_only(&user)?;
        let mut subscription = webhook_subscription;
        subscription
            .update()
            .approved_at(Some(crate::php::date::stored_now()?))
            .rejected_at(None::<Timestamp>)
            .await?;

        Ok(Redirect::to(base).with("status", trans("Webhook-Subscription freigegeben.").await?))
    }

    pub async fn destroy(
        Authenticated(user): Authenticated<User>,
        webhook_subscription: WebhookSubscription,
        request: Request,
    ) -> laravel::Result<Redirect> {
        let base = base_url(&request).await?;
        board_only(&user)?;
        let mut subscription = webhook_subscription;
        subscription.update().approved_at(None::<Timestamp>).await?;

        Ok(Redirect::to(base).with("status", trans("Freigabe zurückgezogen.").await?))
    }
}

/// `reject()`: only a request that is still pending; anything else is left as it is, silently.
pub mod rejection {
    use super::*;

    pub async fn store(
        Authenticated(user): Authenticated<User>,
        webhook_subscription: WebhookSubscription,
        request: Request,
    ) -> laravel::Result<Redirect> {
        let base = base_url(&request).await?;
        board_only(&user)?;
        let mut subscription = webhook_subscription;
        if subscription.approved_at.is_some() || subscription.rejected_at.is_some() {
            return Ok(Redirect::to(base));
        }
        subscription
            .update()
            .rejected_at(Some(crate::php::date::stored_now()?))
            .await?;

        Ok(Redirect::to(base).with("status", trans("Webhook-Subscription abgelehnt.").await?))
    }
}

fn row(subscription: &WebhookSubscription, base: &str) -> Row {
    Row {
        id: subscription.id,
        url: subscription.url.clone(),
        // `user_id` cascades on delete, so the PHP page's `#<id>` fallback never shows.
        owner: subscription.user.name.clone(),
        resources: subscription.resources.0.clone(),
        requested_at: subscription.created_at.map(LocalMoment::of),
        blocked: None,
        approval_url: format!("{base}/{}/approval", subscription.id),
        rejection_url: format!("{base}/{}/rejection", subscription.id),
    }
}

async fn still_blocked(subscription: &WebhookSubscription) -> laravel::Result<Option<Block>> {
    let (label, explanation, color) = if !subscription.active {
        (
            "Pausiert",
            "Vom Besitzer pausiert — erhält trotz Freigabe keine Zustellungen.",
            "zinc",
        )
    } else if subscription.disabled_at.is_some() {
        (
            "Deaktiviert",
            "Automatisch deaktiviert nach wiederholten Zustellungsfehlern.",
            "red",
        )
    } else {
        return Ok(None);
    };

    Ok(Some(Block {
        label: trans(label).await?,
        explanation: trans(explanation).await?,
        color,
    }))
}

/// `BoardGate` in `mount()` and in every action's policy check.
fn board_only(user: &User) -> laravel::Result<()> {
    if board::allows(user) {
        Ok(())
    } else {
        Err(laravel::abort(403))
    }
}

async fn base_url(request: &Request) -> laravel::Result<String> {
    Ok(url::to(&format!("{}/admin/webhooks", existing_country(request).await?)))
}
