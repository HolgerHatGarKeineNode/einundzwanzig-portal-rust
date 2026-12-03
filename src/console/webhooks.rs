//! The admin side of webhook subscriptions: approving or rejecting a new one, and re-queuing the
//! failed deliveries of one that works again.

use laravel::console::{Console, command};
use laravel::model::update;

use crate::changes::DeliverWebhook;
use crate::models::{WebhookDelivery, WebhookSubscription};
use crate::php;

const NOT_FOUND: &str = "No such webhook subscription.";

/// Re-queue a webhook subscription's failed deliveries.
#[command("webhook:retry")]
async fn retry(
    /// Webhook subscription id.
    subscription: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(subscription) = find(&subscription).await? else {
        console.error(NOT_FOUND);
        return Ok(1);
    };
    if subscription.approved_at.is_none() || !subscription.active || subscription.disabled_at.is_some() {
        console.error("This subscription is pending, paused or disabled — re-enable it first (PATCH), then retry.");
        return Ok(1);
    }

    let deliveries = WebhookDelivery::query()
        .filter(
            WebhookDelivery::subscription_id.eq(subscription.id)
                & WebhookDelivery::failed_at.is_not_null()
                & WebhookDelivery::delivered_at.is_null(),
        )
        .order_by(WebhookDelivery::id)
        .get()
        .await?;
    let count = deliveries.len();
    for mut delivery in deliveries {
        update!(delivery { failed_at: None }).await?;
        DeliverWebhook {
            subscription_id: subscription.id,
            delivery_id: delivery.id,
        }
        .dispatch()
        .await?;
    }
    console.info(format!("{count} delivery(ies) re-queued."));

    Ok(0)
}

/// Approve a pending webhook subscription, or list pending ones.
#[command("webhook:approve")]
async fn approve(
    /// Webhook subscription id.
    subscription: Option<String>,
    /// List pending subscriptions instead of approving one.
    #[arg(long)]
    list: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    if list {
        return list_pending(console).await;
    }
    let Some(id) = subscription else {
        console.error("Provide a subscription id to approve, or --list to see pending ones.");
        return Ok(1);
    };
    let Some(mut subscription) = find(&id).await? else {
        console.error(NOT_FOUND);
        return Ok(1);
    };
    if subscription.approved_at.is_some() {
        console.error("This subscription is already approved.");
        return Ok(1);
    }

    update!(subscription {
        approved_at: Some(php::date::stored_now()?),
        rejected_at: None,
    })
    .await?;
    console.info(format!("Subscription #{} approved.", subscription.id));

    Ok(0)
}

/// Reject a pending webhook subscription.
#[command("webhook:reject")]
async fn reject(
    /// Webhook subscription id.
    subscription: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(mut subscription) = find(&subscription).await? else {
        console.error(NOT_FOUND);
        return Ok(1);
    };
    if subscription.approved_at.is_some() {
        console.error("This subscription is already approved — reject only applies to a pending one.");
        return Ok(1);
    }
    if subscription.rejected_at.is_some() {
        console.error("This subscription was already rejected.");
        return Ok(1);
    }

    update!(subscription {
        rejected_at: Some(php::date::stored_now()?)
    })
    .await?;
    console.info(format!("Subscription #{} rejected.", subscription.id));

    Ok(0)
}

async fn list_pending(console: &mut Console) -> laravel::Result<u8> {
    let pending = WebhookSubscription::query()
        .filter(WebhookSubscription::approved_at.is_null() & WebhookSubscription::rejected_at.is_null())
        .order_by(WebhookSubscription::created_at)
        .order_by(WebhookSubscription::id)
        .get()
        .await?;
    if pending.is_empty() {
        console.info("No pending subscriptions.");
        return Ok(0);
    }

    console.table(
        ["ID", "User", "URL", "Resources", "Created"],
        pending.iter().map(|subscription| {
            [
                subscription.id.to_string(),
                subscription.user_id.to_string(),
                subscription.url.clone(),
                subscription.resources.0.join(", "),
                subscription
                    .created_at
                    .as_ref()
                    .map(php::date::iso8601)
                    .unwrap_or_default(),
            ]
        }),
    );

    Ok(0)
}

/// `WebhookSubscription::find($id)`. Postgres refused an id that is not an integer with an SQL
/// error, which the PHP command passed on as a crash; here it is simply not found.
async fn find(id: &str) -> laravel::Result<Option<WebhookSubscription>> {
    match id.trim().parse::<i64>() {
        Ok(id) => WebhookSubscription::find(id).await,
        Err(_) => Ok(None),
    }
}
