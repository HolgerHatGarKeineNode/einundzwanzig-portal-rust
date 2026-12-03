//! The housekeeping the scheduler runs: spent login challenges, the change feed's tail and every
//! meetup's activity flags.

use laravel::console::{Console, command};
use laravel::prelude::*;
use laravel::stream::TryStreamExt;
use laravel::time::SignedDuration;

use crate::config::services::ChangeFeedConfig;
use crate::models::{ApiChange, LoginKey, Meetup};
use crate::php;

/// Delete login challenges older than a day; a wallet or signer answers one within minutes.
#[command("loginkeys:cleanup")]
async fn cleanup_login_keys() -> laravel::Result<()> {
    let cutoff = php::date::stored_now()? - 24.hours();
    LoginKey::query()
        .filter(LoginKey::created_at.lt(cutoff))
        .delete()
        .await?;

    Ok(())
}

/// Delete change feed entries older than the retention period.
#[command("api-changes:prune")]
async fn prune_changes(
    /// Retention in days; defaults to CHANGE_LOG_PRUNE_DAYS.
    #[arg(long)]
    days: Option<String>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let days = match days {
        Some(days) => php::int_cast(&days),
        None => i64::from(laravel::config().section::<ChangeFeedConfig>().prune_days),
    };
    if days < 1 {
        console.error("Die Aufbewahrungsfrist muss mindestens einen Tag betragen.");
        return Ok(1);
    }

    let cutoff = php::date::stored_now()?.checked_sub(SignedDuration::from_hours(days.saturating_mul(24)))?;
    let deleted = ApiChange::query()
        .filter(ApiChange::occurred_at.lt(cutoff))
        .delete()
        .await?;
    console.info(format!(
        "{deleted} Aenderungen vor {} geloescht.",
        php::date::sql(&cutoff)
    ));

    Ok(0)
}

/// Recalculate is_active and last_event_at for every meetup based on its events.
#[command("meetups:update-activity")]
async fn update_meetup_activity(console: &mut Console) -> laravel::Result<()> {
    let mut pages = Meetup::query().chunk_by_id(200);
    while let Some(meetups) = pages.try_next().await? {
        for mut meetup in meetups {
            meetup.recalculate_activity(None).await?;
        }
    }
    console.info("Meetup activity flags updated.");

    Ok(())
}
