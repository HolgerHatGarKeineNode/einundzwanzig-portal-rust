use std::sync::LazyLock;

use app::changes::DeliverWebhook;
use app::models::{ApiChange, LoginKey, Meetup, MeetupEvent, WebhookDelivery, WebhookSubscription};
use laravel::Application;
use laravel::db::Json;
use laravel::model::create;
use laravel::queue;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

/// The PHP app's schedule, as `tools/schedule-oracle/list.php` printed it.
static PHP_SCHEDULE: LazyLock<Vec<Value>> =
    LazyLock::new(|| serde_json::from_str(include_str!("fixtures/schedule_old.json")).unwrap());

/// The PHP entries the Rust app does not run yet: the NIP-52 RSVP ingest is a package of its own.
const NOT_PORTED: [&str; 1] = ["nostr:ingest-rsvps"];

const NOW: &str = "2026-12-10T12:00:00Z";

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn lines(output: &str) -> Vec<&str> {
    output.lines().collect()
}

#[laravel::test]
async fn the_schedule_is_the_php_apps(app: Application) {
    let result = app.command("schedule:list --json").await;
    result.assert_successful();
    let php_entries: Vec<&Value> = PHP_SCHEDULE
        .iter()
        .filter(|event| !NOT_PORTED.contains(&event["command"].as_str().unwrap()))
        .collect();
    // The listing has no field for an overlap guard. This warning stands in for it: it is printed
    // only when a task takes a lock while the cache keeps locks in one process, as it does in
    // tests, and the rebroadcast is the one PHP entry with `withoutOverlapping`.
    let guarded: Vec<&str> = php_entries
        .iter()
        .filter(|event| event["without_overlapping"] == true)
        .map(|event| event["command"].as_str().unwrap())
        .collect();
    assert_eq!(guarded, ["nostr:rebroadcast-calendar --force"]);
    result.assert_error_output_contains("keeps its locks in one process");

    let listed: Vec<Value> = serde_json::from_str(result.output().trim()).unwrap();
    let new: Vec<Value> = listed
        .iter()
        .map(|task| {
            json!({
                "expression": task["expression"],
                "command": artisan_command_line(task["command"].as_str().unwrap()),
                "timezone": task["timezone"],
                "on_one_server": task["on_one_server"],
                "environments": task["environments"],
            })
        })
        .collect();
    let php: Vec<Value> = php_entries
        .iter()
        .map(|event| {
            assert_eq!(event["run_in_background"], false);
            json!({
                "expression": event["expression"],
                "command": event["command"],
                "timezone": event["timezone"],
                "on_one_server": event["on_one_server"],
                "environments": [],
            })
        })
        .collect();

    assert_eq!(new, php);
}

/// `app nostr:publish '--model=Meetup'` as artisan wrote it: `nostr:publish --model=Meetup`.
fn artisan_command_line(listed: &str) -> String {
    let (_binary, arguments) = listed.split_once(' ').unwrap();

    arguments.replace('\'', "")
}

#[laravel::test]
async fn a_login_challenge_lasts_a_day(app: Application) -> laravel::Result<()> {
    app.travel_to(at(NOW));
    create!(LoginKey::factory() { created_at: at("2026-12-09T11:59:59Z") }).await?;
    let day_old = create!(LoginKey::factory() { created_at: at("2026-12-09T12:00:00Z") }).await?;
    let fresh = create!(LoginKey::factory() { created_at: at("2026-12-10T11:00:00Z") }).await?;

    let result = app.command("loginkeys:cleanup").await;
    result.assert_successful();
    assert_eq!((result.output(), result.error_output()), ("", ""));

    let left: Vec<i64> = LoginKey::query()
        .order_by(LoginKey::id)
        .get()
        .await?
        .iter()
        .map(|key| key.id)
        .collect();
    assert_eq!(left, [day_old.id, fresh.id]);

    Ok(())
}

#[laravel::test]
async fn pruning_keeps_the_changes_inside_the_retention_period(app: Application) -> laravel::Result<()> {
    app.travel_to(at(NOW));
    create!(ApiChange::factory() { occurred_at: at("2026-12-08T11:59:59Z") }).await?;
    let kept = create!(ApiChange::factory() { occurred_at: at("2026-12-08T12:00:00Z") }).await?;

    let result = app.command("api-changes:prune --days=2").await;
    result.assert_successful();
    assert_eq!(
        lines(result.error_output()),
        ["1 Aenderungen vor 2026-12-08 12:00:00 geloescht."]
    );

    let left: Vec<i64> = ApiChange::query().get().await?.iter().map(|change| change.id).collect();
    assert_eq!(left, [kept.id]);

    Ok(())
}

#[laravel::test]
async fn the_retention_period_is_read_like_php_casts_it(app: Application) {
    app.travel_to(at(NOW));

    for days in ["0", "-3", "abc", ""] {
        let result = app.command_args(["api-changes:prune", &format!("--days={days}")]).await;
        result.assert_exit_code(1);
        assert_eq!(
            lines(result.error_output()),
            ["Die Aufbewahrungsfrist muss mindestens einen Tag betragen."],
            "--days={days}"
        );
    }
    app.command("api-changes:prune --days=3x")
        .await
        .assert_successful()
        .assert_error_output_contains("vor 2026-12-07 12:00:00 geloescht.");
}

fn retention_of_five_days() -> Application {
    app::testing::configure()
        .with_env("CHANGE_LOG_PRUNE_DAYS", "5")
        .create()
}

#[laravel::test(app = retention_of_five_days)]
async fn without_days_the_configured_retention_applies(app: Application) {
    app.travel_to(at(NOW));

    app.command("api-changes:prune")
        .await
        .assert_successful()
        .assert_error_output_contains("0 Aenderungen vor 2026-12-05 12:00:00 geloescht.");
}

#[laravel::test]
async fn the_activity_run_brings_every_meetup_up_to_date(app: Application) -> laravel::Result<()> {
    app.travel_to(at(NOW));
    let revived = Meetup::factory().create().await?;
    let lapsed = Meetup::factory().create().await?;
    create!(MeetupEvent::factory() { meetup_id: revived.id, start: at("2026-10-01T18:00:00Z") }).await?;
    create!(MeetupEvent::factory() { meetup_id: lapsed.id, start: at("2025-11-01T18:00:00Z") }).await?;
    laravel::db::query!("UPDATE meetups SET is_active = (id = {lapsed.id}), last_event_at = NULL")
        .statement()
        .await?;

    let result = app.command("meetups:update-activity").await;
    result.assert_successful();
    assert_eq!(lines(result.error_output()), ["Meetup activity flags updated."]);

    let revived = Meetup::find(revived.id).await?.unwrap();
    assert!(revived.is_active);
    assert_eq!(revived.last_event_at, Some(at("2026-10-01T18:00:00Z")));
    let lapsed = Meetup::find(lapsed.id).await?.unwrap();
    assert!(!lapsed.is_active);
    assert_eq!(lapsed.last_event_at, Some(at("2025-11-01T18:00:00Z")));

    Ok(())
}

async fn subscription(approved: bool, active: bool) -> laravel::Result<WebhookSubscription> {
    create!(WebhookSubscription::factory() {
        approved_at: approved.then(|| at("2026-12-01T09:00:00Z")),
        active: active,
    })
    .await
}

#[laravel::test]
async fn a_retry_requeues_the_failed_deliveries(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let retried = subscription(true, true).await?;
    let other = subscription(true, true).await?;
    let failed_at = at("2026-12-09T08:00:00Z");
    let first = create!(WebhookDelivery::factory() { subscription_id: retried.id, failed_at: failed_at }).await?;
    create!(WebhookDelivery::factory() {
        subscription_id: retried.id,
        failed_at: failed_at,
        delivered_at: at("2026-12-09T09:00:00Z"),
    })
    .await?;
    create!(WebhookDelivery::factory() { subscription_id: retried.id }).await?;
    let second = create!(WebhookDelivery::factory() { subscription_id: retried.id, failed_at: failed_at }).await?;
    create!(WebhookDelivery::factory() { subscription_id: other.id, failed_at: failed_at }).await?;

    let result = app.command(&format!("webhook:retry {}", retried.id)).await;
    result.assert_successful();
    assert_eq!(lines(result.error_output()), ["2 delivery(ies) re-queued."]);

    let pushed: Vec<(i64, i64)> = queue
        .pushed::<DeliverWebhook>()
        .iter()
        .map(|job| (job.subscription_id, job.delivery_id))
        .collect();
    assert_eq!(pushed, [(retried.id, first.id), (retried.id, second.id)]);
    for delivery in [first, second] {
        assert_eq!(WebhookDelivery::find(delivery.id).await?.unwrap().failed_at, None);
    }

    Ok(())
}

#[laravel::test]
async fn a_retry_waits_until_the_owner_reenables_the_subscription(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let paused = subscription(true, false).await?;
    let pending = subscription(false, true).await?;
    let disabled = subscription(true, true).await?;
    laravel::db::query!("UPDATE webhook_subscriptions SET disabled_at = now() WHERE id = {disabled.id}")
        .statement()
        .await?;

    for id in [paused.id, pending.id, disabled.id] {
        let result = app.command(&format!("webhook:retry {id}")).await;
        result.assert_exit_code(1);
        assert_eq!(
            lines(result.error_output()),
            ["This subscription is pending, paused or disabled — re-enable it first (PATCH), then retry."]
        );
    }
    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test]
async fn an_unknown_subscription_is_reported(app: Application) {
    for command in [
        "webhook:retry 999999",
        "webhook:approve 999999",
        "webhook:reject 999999",
        "webhook:reject abc",
    ] {
        let result = app.command(command).await;
        result.assert_exit_code(1);
        assert_eq!(
            lines(result.error_output()),
            ["No such webhook subscription."],
            "{command}"
        );
    }

    let result = app.command("webhook:approve").await;
    result.assert_exit_code(1);
    assert_eq!(
        lines(result.error_output()),
        ["Provide a subscription id to approve, or --list to see pending ones."]
    );
}

#[laravel::test]
async fn approving_clears_an_earlier_rejection(app: Application) -> laravel::Result<()> {
    app.travel_to(at(NOW));
    let rejected = create!(WebhookSubscription::factory() { rejected_at: at("2026-12-02T10:00:00Z") }).await?;

    let result = app.command(&format!("webhook:approve {}", rejected.id)).await;
    result.assert_successful();
    assert_eq!(
        lines(result.error_output()),
        [format!("Subscription #{} approved.", rejected.id)]
    );
    let approved = WebhookSubscription::find(rejected.id).await?.unwrap();
    assert_eq!((approved.approved_at, approved.rejected_at), (Some(at(NOW)), None));

    let result = app.command(&format!("webhook:approve {}", rejected.id)).await;
    result.assert_exit_code(1);
    assert_eq!(lines(result.error_output()), ["This subscription is already approved."]);

    Ok(())
}

#[laravel::test]
async fn only_a_pending_subscription_can_be_rejected(app: Application) -> laravel::Result<()> {
    app.travel_to(at(NOW));
    let pending = subscription(false, true).await?;
    let approved = subscription(true, true).await?;

    let result = app.command(&format!("webhook:reject {}", pending.id)).await;
    result.assert_successful();
    assert_eq!(
        lines(result.error_output()),
        [format!("Subscription #{} rejected.", pending.id)]
    );
    assert_eq!(
        WebhookSubscription::find(pending.id).await?.unwrap().rejected_at,
        Some(at(NOW))
    );

    let result = app.command(&format!("webhook:reject {}", pending.id)).await;
    result.assert_exit_code(1);
    assert_eq!(
        lines(result.error_output()),
        ["This subscription was already rejected."]
    );

    let result = app.command(&format!("webhook:reject {}", approved.id)).await;
    result.assert_exit_code(1);
    assert_eq!(
        lines(result.error_output()),
        ["This subscription is already approved — reject only applies to a pending one."]
    );
    assert_eq!(WebhookSubscription::find(approved.id).await?.unwrap().rejected_at, None);

    Ok(())
}

#[laravel::test]
async fn the_list_shows_the_pending_subscriptions_oldest_first(app: Application) -> laravel::Result<()> {
    app.command("webhook:approve --list")
        .await
        .assert_successful()
        .assert_error_output_contains("No pending subscriptions.");

    let newer = create!(WebhookSubscription::factory() {
        url: "https://newer.example/hook",
        resources: Json(vec!["meetups".to_owned(), "meetup-event".to_owned()]),
        created_at: at("2026-12-05T08:00:00Z"),
    })
    .await?;
    let older = create!(WebhookSubscription::factory() {
        url: "https://older.example/hook",
        created_at: at("2026-12-01T08:00:00Z"),
    })
    .await?;
    create!(WebhookSubscription::factory() { url: "https://approved.example/hook", approved_at: at(NOW) }).await?;
    create!(WebhookSubscription::factory() { url: "https://rejected.example/hook", rejected_at: at(NOW) }).await?;

    let result = app.command("webhook:approve --list").await;
    result.assert_successful();
    let rows: Vec<Vec<String>> = result
        .output()
        .lines()
        .filter(|line| line.contains("example/hook"))
        .map(|line| {
            line.split(['│', '┆', '|'])
                .map(str::trim)
                .filter(|cell| !cell.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .collect();
    let row = |subscription: &WebhookSubscription, resources: &str, created: &str| {
        [
            subscription.id.to_string(),
            subscription.user_id.to_string(),
            subscription.url.clone(),
            resources.to_owned(),
            created.to_owned(),
        ]
        .to_vec()
    };
    assert_eq!(
        rows,
        [
            row(&older, "meetups", "2026-12-01T08:00:00+00:00"),
            row(&newer, "meetups, meetup-event", "2026-12-05T08:00:00+00:00"),
        ]
    );

    Ok(())
}
