//! The NIP-52 publishers as the PHP app ran them from 2026-11-17 on: a record counts as published
//! only once a quorum of relays accepted it, one rejected record no longer holds the queue, no date
//! further ahead than the horizon is sent, and `nostr:rebroadcast-calendar` offers each relay what
//! it lacks. Modelled on the PHP tests NostrPublishQuorumTest, NostrPublishQueueSelfHealingTest,
//! NostrCalendarHorizonTest and RebroadcastCalendarEventsTest; the relays run on 127.0.0.1.

mod fake_relay;
mod log_capture;

use std::future::IntoFuture;
use std::sync::LazyLock;

use app::models::{City, Country, Meetup, MeetupEvent};
use fake_relay::{Answer, Event, FakeRelay, dead_relay, pubkey, signed_with_tags, test_key};
use k256::schnorr::SigningKey;
use laravel::db::{self, Values, col};
use laravel::model::{create, update};
use laravel::testing::TestCommandResult;
use laravel::testing::prelude::*;
use laravel::time::{Span, Timestamp, ToSpan};
use log_capture::Logs;
use serde_json::Value;

/// A publisher key and its relays; `None` is a relay nobody listens on.
struct Rig {
    key: SigningKey,
    relays: Vec<Option<FakeRelay>>,
    urls: Vec<String>,
}

impl Rig {
    fn new(answers: &[Option<Answer>]) -> Self {
        let relays: Vec<Option<FakeRelay>> = answers.iter().map(|answer| answer.map(FakeRelay::answering)).collect();
        let urls = relays
            .iter()
            .map(|relay| relay.as_ref().map_or_else(dead_relay, |relay| relay.url.clone()))
            .collect();

        Self {
            key: test_key(),
            relays,
            urls,
        }
    }

    fn app(&self, envs: &[(&str, &str)]) -> Application {
        app::testing::configure()
            .with_env("APP_URL", "http://portal.test")
            .with_env("NOSTR_PUBLISHER_NSEC", hex::encode(self.key.to_bytes()))
            .with_env("NOSTR_RELAYS", self.urls.join(","))
            .with_envs(envs.iter().map(|(key, value)| (*key, *value)))
            .create()
    }

    fn relay(&self, index: usize) -> &FakeRelay {
        self.relays[index].as_ref().expect("a listening relay")
    }

    fn pubkey(&self) -> String {
        pubkey(&self.key)
    }

    /// The `d` tags of the events of `kind` relay `index` was sent, in order.
    fn sent(&self, index: usize, kind: u32) -> Vec<String> {
        self.events(index)
            .iter()
            .filter(|event| event.kind == kind)
            .map(d_tag)
            .collect()
    }

    /// The events relay `index` was sent, each checked against its id and signature.
    fn events(&self, index: usize) -> Vec<Event> {
        self.relay(index)
            .published()
            .into_iter()
            .map(|event| {
                let event: Event = serde_json::from_value(event).unwrap();
                assert!(event.verify(), "{event:?}");
                event
            })
            .collect()
    }

    /// Every `#d` value asked of relay `index`.
    fn asked(&self, index: usize) -> Vec<String> {
        self.relay(index)
            .filters()
            .iter()
            .flat_map(|filter| filter["#d"].as_array().cloned().unwrap_or_default())
            .map(|d_tag| d_tag.as_str().unwrap().to_owned())
            .collect()
    }

    fn refuse(&self, d_tags: &[String]) {
        for relay in self.relays.iter().flatten() {
            relay.refuse_d_tags(d_tags);
        }
    }
}

macro_rules! rig {
    ($rig:ident, $app:ident, [$($answer:expr),+] $(, $env:expr)*) => {
        static $rig: LazyLock<Rig> = LazyLock::new(|| Rig::new(&[$($answer),+]));

        fn $app() -> Application {
            $rig.app(&[$($env),*])
        }
    };
}

const ACCEPT: Option<Answer> = Some(Answer::Accept);
const REFUSE: Option<Answer> = Some(Answer::Refuse);
const DEAD: Option<Answer> = None;

fn d_tag(event: &Event) -> String {
    event
        .tags
        .iter()
        .find(|tag| tag[0] == "d")
        .map(|tag| tag[1].clone())
        .unwrap_or_default()
}

fn event_d(event: &MeetupEvent) -> String {
    format!("meetup-event-{}", event.id)
}

fn meetup_d(meetup: &Meetup) -> String {
    format!("meetup-{}", meetup.id)
}

fn in_days(days: i64) -> Timestamp {
    later(days.days())
}

fn later(span: Span) -> Timestamp {
    laravel::now().plus(span).timestamp()
}

async fn cancel(event: &MeetupEvent) -> laravel::Result<()> {
    let id = event.id;
    db::query!("UPDATE meetup_events SET cancelled_at = now() WHERE id = {id}")
        .statement()
        .await?;

    Ok(())
}

/// What an organiser may do while a run reads the relays: turn the date into one four years ahead.
async fn move_beyond_the_horizon(event: &MeetupEvent) -> laravel::Result<()> {
    let id = event.id;
    db::query!("UPDATE meetup_events SET start = now() + interval '4 years' WHERE id = {id}")
        .statement()
        .await?;

    Ok(())
}

/// A German city whose meetups publish to Nostr.
async fn city() -> laravel::Result<City> {
    let germany = create!(Country::factory() { name: "Deutschland", code: "de" }).await?;

    create!(City::factory() { country: &germany, latitude: 52.52, longitude: 13.405 }).await
}

async fn meetup(city: &City) -> laravel::Result<Meetup> {
    create!(Meetup::factory() { city, nostr_publishing_enabled: true }).await
}

async fn date(meetup: &Meetup, start: Timestamp) -> laravel::Result<MeetupEvent> {
    create!(MeetupEvent::factory() { meetup, start }).await
}

/// Marked as published under the rig's key, as the publisher leaves a record.
async fn published_meetup(rig: &Rig, city: &City) -> laravel::Result<Meetup> {
    let meetup = meetup(city).await?;
    mark(rig, "meetups", meetup.id, 31924, &meetup_d(&meetup)).await?;

    Ok(Meetup::find(meetup.id).await?.unwrap())
}

async fn published_date(rig: &Rig, meetup: &Meetup, start: Timestamp) -> laravel::Result<MeetupEvent> {
    let event = date(meetup, start).await?;
    mark(rig, "meetup_events", event.id, 31923, &event_d(&event)).await?;

    fresh(&event).await
}

async fn mark(rig: &Rig, table: &str, id: i64, kind: u32, d_tag: &str) -> laravel::Result<()> {
    db::table(table)
        .filter(col("id").eq(id))
        .update(Values::new().set("nostr_coordinate", format!("{kind}:{}:{d_tag}", rig.pubkey())))
        .await?;

    Ok(())
}

async fn fresh(event: &MeetupEvent) -> laravel::Result<MeetupEvent> {
    Ok(MeetupEvent::find(event.id).await?.unwrap())
}

fn output(result: &TestCommandResult) -> String {
    format!("{}{}", result.output(), result.error_output())
}

const PUBLISH_EVENTS: &str = "nostr:publish-calendar --model=MeetupEvent --sleep=0";
const PUBLISH_MEETUPS: &str = "nostr:publish-calendar --model=Meetup --sleep=0";
const REBROADCAST_EVENTS: &str = "nostr:rebroadcast-calendar --model=MeetupEvent --force --sleep=0";
const REBROADCAST_MEETUPS: &str = "nostr:rebroadcast-calendar --model=Meetup --force --sleep=0";

// --- The quorum -------------------------------------------------------------------------------

rig!(
    ONE_OF_THREE,
    one_of_three_app,
    [ACCEPT, REFUSE, REFUSE],
    ("NOSTR_PUBLISH_QUORUM", "2")
);

#[laravel::test(app = one_of_three_app)]
async fn a_date_one_of_three_relays_accepted_is_not_published(app: Application) -> laravel::Result<()> {
    ONE_OF_THREE.relay(1).refuse_with("rate-limited: slow down");
    ONE_OF_THREE.relay(2).refuse_with("blocked: pubkey not admitted");
    let date = date(&meetup(&city().await?).await?, in_days(7)).await?;

    let result = app.command(PUBLISH_EVENTS).await;

    assert_eq!(result.exit_code(), 1, "{result:?}");
    // Each relay's refusal reaches the operator instead of being dropped.
    assert!(output(&result).contains(&format!("{}: rate-limited: slow down", ONE_OF_THREE.urls[1])));
    let date = fresh(&date).await?;
    assert_eq!((date.nostr_coordinate, date.nostr_publish_attempts), (None, 1));

    Ok(())
}

rig!(
    TWO_OF_THREE,
    two_of_three_app,
    [ACCEPT, ACCEPT, REFUSE],
    ("NOSTR_PUBLISH_QUORUM", "2")
);

#[laravel::test(app = two_of_three_app)]
async fn a_date_two_of_three_relays_accepted_is_published(app: Application) -> laravel::Result<()> {
    let date = date(&meetup(&city().await?).await?, in_days(7)).await?;

    let result = app.command(PUBLISH_EVENTS).await;

    assert_eq!(result.exit_code(), 0, "{result:?}");
    assert!(fresh(&date).await?.nostr_coordinate.is_some());
    // Offered to every configured relay, the refusing one included.
    for relay in 0..3 {
        assert_eq!(TWO_OF_THREE.sent(relay, 31923), [event_d(&date)]);
    }

    Ok(())
}

rig!(SINGLE, single_app, [ACCEPT], ("NOSTR_PUBLISH_QUORUM", "2"));

#[laravel::test(app = single_app)]
async fn the_quorum_never_asks_for_more_relays_than_are_configured(app: Application) -> laravel::Result<()> {
    let date = date(&meetup(&city().await?).await?, in_days(7)).await?;

    app.command(PUBLISH_EVENTS).await.assert_successful();

    assert!(fresh(&date).await?.nostr_coordinate.is_some());

    Ok(())
}

// --- One record must not hold the queue -------------------------------------------------------

rig!(STEP_OVER, step_over_app, [ACCEPT]);

#[laravel::test(app = step_over_app)]
async fn a_record_rejected_three_times_is_stepped_over_and_the_one_behind_it_published(
    app: Application,
) -> laravel::Result<()> {
    let (logs, _guard) = Logs::capture();
    let meetup = meetup(&city().await?).await?;
    let blocked = date(&meetup, in_days(1)).await?;
    let behind = date(&meetup, in_days(7)).await?;
    STEP_OVER.refuse(&[event_d(&blocked)]);

    // Each of three runs ends at the same record, which is the block being measured.
    for attempts in 1..=3 {
        let result = app.command(PUBLISH_EVENTS).await;
        assert_eq!(result.exit_code(), 1, "{result:?}");
        assert_eq!(fresh(&blocked).await?.nostr_publish_attempts, attempts);
        assert_eq!(fresh(&behind).await?.nostr_coordinate, None);
    }

    let result = app.command(PUBLISH_EVENTS).await;

    assert_eq!(result.exit_code(), 0, "{result:?}");
    assert!(output(&result).contains(&format!("Skipping MeetupEvent #{}", blocked.id)));
    assert!(fresh(&behind).await?.nostr_coordinate.is_some());
    // Accepted elsewhere in the same run, so the stepped-over record is offered once more at the
    // end: a fourth transmission, a fourth rejection, a fourth attempt.
    let sent = STEP_OVER.sent(0, 31923);
    assert_eq!(sent.iter().filter(|d_tag| **d_tag == event_d(&blocked)).count(), 4);
    assert!(sent.contains(&event_d(&behind)));
    let blocked_now = fresh(&blocked).await?;
    assert_eq!(
        (blocked_now.nostr_coordinate, blocked_now.nostr_publish_attempts),
        (None, 4)
    );

    let skipped = logs.warned("Nostr calendar publish skipped after repeated failures");
    assert_eq!(skipped.len(), 1, "{:?}", logs.warnings());
    assert_eq!(skipped[0].field("model"), Some("MeetupEvent"));
    assert_eq!(skipped[0].field("id"), Some(blocked.id.to_string().as_str()));
    assert_eq!(skipped[0].field("attempts"), Some("3"));

    Ok(())
}

rig!(CHANGED, changed_app, [ACCEPT]);

#[laravel::test(app = changed_app)]
async fn a_skipped_record_is_tried_again_as_soon_as_its_payload_changes(app: Application) -> laravel::Result<()> {
    let meetup = meetup(&city().await?).await?;
    let mut blocked = create!(MeetupEvent::factory() {
        meetup: &meetup,
        start: in_days(1),
        description: "Ein Text, den die Relays nicht mochten.",
    })
    .await?;
    CHANGED.refuse(&[event_d(&blocked)]);
    for _ in 0..3 {
        assert_eq!(app.command(PUBLISH_EVENTS).await.exit_code(), 1);
    }

    // Nothing is retried while the payload is the one that was refused.
    app.command(PUBLISH_EVENTS).await.assert_successful();
    assert_eq!(fresh(&blocked).await?.nostr_coordinate, None);
    assert_eq!(CHANGED.sent(0, 31923).len(), 3);

    // The organiser edits the description: a different payload, to which the count does not apply.
    update!(blocked {
        description: "Ein anderer Text."
    })
    .await?;
    CHANGED.refuse(&[]);
    app.command(PUBLISH_EVENTS).await.assert_successful();

    let blocked = fresh(&blocked).await?;
    assert!(blocked.nostr_coordinate.is_some());
    assert_eq!(
        (blocked.nostr_publish_attempts, blocked.nostr_publish_failed_hash),
        (0, None)
    );

    Ok(())
}

rig!(OUTAGE, outage_app, [ACCEPT]);

/// Three strikes cannot tell an outage from a bad text; an acceptance in the same run can.
#[laravel::test(app = outage_app)]
async fn a_record_abandoned_in_an_outage_is_offered_again_once_a_run_publishes_anything(
    app: Application,
) -> laravel::Result<()> {
    let meetup = meetup(&city().await?).await?;
    let abandoned = create!(MeetupEvent::factory() {
        meetup: &meetup,
        start: in_days(1),
        description: "Ein völlig gewöhnlicher Text.",
    })
    .await?;
    let behind = date(&meetup, in_days(7)).await?;
    OUTAGE.refuse(&[event_d(&abandoned), event_d(&behind)]);
    for _ in 0..5 {
        assert_eq!(app.command(PUBLISH_EVENTS).await.exit_code(), 1);
    }
    let during_outage = fresh(&abandoned).await?;
    assert_eq!(
        (
            during_outage.nostr_publish_attempts,
            during_outage.nostr_coordinate.as_deref()
        ),
        (3, None)
    );
    assert_eq!(fresh(&behind).await?.nostr_coordinate, None);

    // The relays come back; nobody edits anything.
    OUTAGE.refuse(&[]);
    let result = app.command(PUBLISH_EVENTS).await;

    assert_eq!(result.exit_code(), 0, "{result:?}");
    assert!(output(&result).contains(&format!("Re-offering MeetupEvent #{}", abandoned.id)));
    let abandoned = fresh(&abandoned).await?;
    assert!(abandoned.nostr_coordinate.is_some());
    assert_eq!(abandoned.description, during_outage.description);
    assert_eq!(
        (abandoned.nostr_publish_attempts, abandoned.nostr_publish_failed_hash),
        (0, None)
    );
    assert!(fresh(&behind).await?.nostr_coordinate.is_some());

    Ok(())
}

rig!(STILL_REJECTED, still_rejected_app, [ACCEPT]);

#[laravel::test(app = still_rejected_app)]
async fn a_record_rejected_beside_accepted_ones_keeps_being_counted_and_reported(
    app: Application,
) -> laravel::Result<()> {
    let (logs, _guard) = Logs::capture();
    let meetup = meetup(&city().await?).await?;
    let blocked = date(&meetup, in_days(1)).await?;
    date(&meetup, in_days(7)).await?;
    STILL_REJECTED.refuse(&[event_d(&blocked)]);
    for _ in 0..3 {
        assert_eq!(app.command(PUBLISH_EVENTS).await.exit_code(), 1);
    }

    let result = app.command(PUBLISH_EVENTS).await;
    assert_eq!(result.exit_code(), 0, "{result:?}");
    assert!(output(&result).contains(&format!("Re-offered MeetupEvent #{}", blocked.id)));
    let after_fourth = fresh(&blocked).await?;
    assert_eq!(
        (after_fourth.nostr_coordinate, after_fourth.nostr_publish_attempts),
        (None, 4)
    );

    // A further run with a further acceptable record: the same treatment, not a quieter one.
    let later = date(&meetup, in_days(14)).await?;
    app.command(PUBLISH_EVENTS).await.assert_successful();
    let after_fifth = fresh(&blocked).await?;
    assert_eq!(
        (after_fifth.nostr_coordinate, after_fifth.nostr_publish_attempts),
        (None, 5)
    );
    assert!(fresh(&later).await?.nostr_coordinate.is_some());

    let rejected: Vec<Option<String>> = logs
        .warned("Nostr calendar publish re-offer rejected")
        .iter()
        .map(|entry| {
            assert_eq!(entry.field("id"), Some(blocked.id.to_string().as_str()));
            entry.field("attempts").map(str::to_owned)
        })
        .collect();
    assert_eq!(rejected, [Some("4".to_owned()), Some("5".to_owned())]);

    Ok(())
}

rig!(NO_EVIDENCE, no_evidence_app, [ACCEPT]);

#[laravel::test(app = no_evidence_app)]
async fn nothing_is_offered_again_in_a_run_without_any_acceptance(app: Application) -> laravel::Result<()> {
    let meetup = meetup(&city().await?).await?;
    let blocked = date(&meetup, in_days(1)).await?;
    let behind = date(&meetup, in_days(7)).await?;
    NO_EVIDENCE.refuse(&[event_d(&blocked), event_d(&behind)]);
    for _ in 0..3 {
        assert_eq!(app.command(PUBLISH_EVENTS).await.exit_code(), 1);
    }

    // The head is stepped over and the record behind it rejected too: no evidence the relays are up.
    assert_eq!(app.command(PUBLISH_EVENTS).await.exit_code(), 1);

    let sent = NO_EVIDENCE.sent(0, 31923);
    assert_eq!(sent.iter().filter(|d_tag| **d_tag == event_d(&blocked)).count(), 3);
    assert!(sent.contains(&event_d(&behind)));
    assert_eq!(fresh(&blocked).await?.nostr_publish_attempts, 3);

    Ok(())
}

rig!(LEGACY, legacy_app, [ACCEPT]);

#[laravel::test(app = legacy_app)]
async fn a_legacy_description_holding_a_line_separator_goes_out_with_an_id_relays_accept(
    app: Application,
) -> laravel::Result<()> {
    let date = date(&meetup(&city().await?).await?, in_days(1)).await?;
    // A row as it lies in the database, written before the save path cleaned these characters.
    db::table("meetup_events")
        .filter(col("id").eq(date.id))
        .update(Values::new().set("description", "Wir treffen uns\u{2028}jeden Dienstag."))
        .await?;

    app.command(PUBLISH_EVENTS).await.assert_successful();

    // `events` checks each id against NIP-01's serialization.
    let events = LEGACY.events(0);
    assert_eq!(events[0].content, "Wir treffen uns\njeden Dienstag.");
    assert!(fresh(&date).await?.nostr_coordinate.is_some());

    Ok(())
}

// --- Batch and run budget ---------------------------------------------------------------------

rig!(BATCH, batch_app, [ACCEPT]);

#[laravel::test(app = batch_app)]
async fn a_run_publishes_a_batch_of_twenty_five(app: Application) -> laravel::Result<()> {
    let meetup = meetup(&city().await?).await?;
    let mut dates = Vec::new();
    for day in 1..=26 {
        dates.push(date(&meetup, in_days(day)).await?);
    }

    app.command(PUBLISH_EVENTS).await.assert_successful();

    let sent = BATCH.sent(0, 31923);
    let expected: Vec<String> = dates[..25].iter().map(event_d).collect();
    assert_eq!(sent, expected);
    assert_eq!(fresh(&dates[25]).await?.nostr_coordinate, None);

    app.command("nostr:publish-calendar --model=MeetupEvent --sleep=0 --limit=1")
        .await
        .assert_successful();
    assert_eq!(BATCH.sent(0, 31923).len(), 26);

    Ok(())
}

rig!(BUDGET, budget_app, [ACCEPT]);

#[laravel::test(app = budget_app)]
async fn a_run_starts_no_transmission_once_its_budget_is_used_up(app: Application) -> laravel::Result<()> {
    let meetup = meetup(&city().await?).await?;
    let first = date(&meetup, in_days(1)).await?;
    let second = date(&meetup, in_days(2)).await?;
    let relay = BUDGET.relay(0);
    relay.hold_answers_to("EVENT");
    app.freeze_time();

    // Four minutes pass while the relay takes its time over the first record.
    let (result, ()) = tokio::join!(app.command(PUBLISH_EVENTS).into_future(), async {
        relay.received("EVENT").await;
        app.travel(241.seconds());
        relay.release();
    });

    assert_eq!(result.exit_code(), 0, "{result:?}");
    assert!(output(&result).contains("Run budget of 240 s used up"));
    assert!(fresh(&first).await?.nostr_coordinate.is_some());
    assert_eq!(fresh(&second).await?.nostr_coordinate, None);

    Ok(())
}

// --- The horizon ------------------------------------------------------------------------------

rig!(FAR_DATE, far_date_app, [ACCEPT]);

#[laravel::test(app = far_date_app)]
async fn publish_leaves_a_far_date_alone_until_it_comes_within_the_horizon(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let meetup = published_meetup(&FAR_DATE, &city().await?).await?;
    let far = date(&meetup, in_days(400)).await?;

    // It is the whole queue, and still nothing is sent, nothing fails, nothing is counted.
    app.command(PUBLISH_EVENTS).await.assert_successful();
    assert!(FAR_DATE.events(0).is_empty());
    let untouched = fresh(&far).await?;
    assert_eq!(
        (untouched.nostr_coordinate, untouched.nostr_publish_attempts),
        (None, 0)
    );

    // 34 days later it starts in 366 days: still outside.
    app.travel(34.days());
    app.command(PUBLISH_EVENTS).await.assert_successful();
    assert_eq!(fresh(&far).await?.nostr_coordinate, None);

    // One more day and the same queue picks it up without anybody touching it.
    app.travel(1.day());
    app.command(PUBLISH_EVENTS).await.assert_successful();
    assert_eq!(
        fresh(&far).await?.nostr_coordinate,
        Some(format!("31923:{}:{}", FAR_DATE.pubkey(), event_d(&far)))
    );
    assert_eq!(FAR_DATE.sent(0, 31923), [event_d(&far)]);

    Ok(())
}

rig!(NEAR_AND_FAR, near_and_far_app, [ACCEPT]);

#[laravel::test(app = near_and_far_app)]
async fn publish_sends_the_date_within_the_horizon_and_neither_sends_nor_counts_the_others(
    app: Application,
) -> laravel::Result<()> {
    app.freeze_second();
    let meetup = published_meetup(&NEAR_AND_FAR, &city().await?).await?;
    let mut far = Vec::new();
    for day in 1..=3 {
        far.push(date(&meetup, in_days(365 + day)).await?);
    }
    let near = date(&meetup, in_days(300)).await?;

    app.command(PUBLISH_EVENTS).await.assert_successful();

    assert_eq!(NEAR_AND_FAR.sent(0, 31923), [event_d(&near)]);
    for event in far {
        let event = fresh(&event).await?;
        assert_eq!((event.nostr_coordinate, event.nostr_publish_attempts), (None, 0));
    }

    Ok(())
}

rig!(FIRST_CALENDAR, first_calendar_app, [ACCEPT]);

#[laravel::test(app = first_calendar_app)]
async fn publish_sends_a_calendar_once_its_meetup_has_a_date_within_the_horizon(
    app: Application,
) -> laravel::Result<()> {
    app.freeze_second();
    let city = city().await?;
    let far_only = meetup(&city).await?;
    let far_date = date(&far_only, in_days(380)).await?;
    let without_dates = meetup(&city).await?;
    let near = meetup(&city).await?;
    date(&near, in_days(14)).await?;

    app.command(PUBLISH_MEETUPS).await.assert_successful();

    assert_eq!(FIRST_CALENDAR.sent(0, 31924), [meetup_d(&near)]);
    assert_eq!(Meetup::find(far_only.id).await?.unwrap().nostr_coordinate, None);
    assert_eq!(Meetup::find(without_dates.id).await?.unwrap().nostr_coordinate, None);

    // Sixteen days on, the 380-day date starts in 364: its calendar follows by itself.
    app.travel(16.days());
    app.command(PUBLISH_MEETUPS).await.assert_successful();

    assert_eq!(FIRST_CALENDAR.sent(0, 31924), [meetup_d(&near), meetup_d(&far_only)]);
    assert_eq!(fresh(&far_date).await?.nostr_coordinate, None);

    Ok(())
}

rig!(LISTED, listed_app, [ACCEPT]);

#[laravel::test(app = listed_app)]
async fn a_calendar_lists_only_the_dates_within_the_horizon(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let meetup = meetup(&city().await?).await?;
    let soon = published_date(&LISTED, &meetup, in_days(7)).await?;
    let at_the_edge = published_date(&LISTED, &meetup, in_days(365)).await?;
    published_date(&LISTED, &meetup, later(365.days().minutes(1))).await?;
    published_date(&LISTED, &meetup, in_days(8 * 365)).await?;
    published_date(&LISTED, &meetup, in_days(-1)).await?;

    app.command(PUBLISH_MEETUPS).await.assert_successful();

    let calendar = &LISTED.events(0)[0];
    let mut listed: Vec<&str> = calendar
        .tags
        .iter()
        .filter(|tag| tag[0] == "a")
        .map(|tag| tag[1].as_str())
        .collect();
    listed.sort_unstable();
    let mut expected = [soon.nostr_coordinate.unwrap(), at_the_edge.nostr_coordinate.unwrap()];
    expected.sort_unstable();
    assert_eq!(listed, expected);

    Ok(())
}

rig!(
    CONFIGURED_HORIZON,
    configured_horizon_app,
    [ACCEPT],
    ("NOSTR_CALENDAR_HORIZON_DAYS", "30")
);

#[laravel::test(app = configured_horizon_app)]
async fn the_horizon_comes_from_the_config(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let meetup = published_meetup(&CONFIGURED_HORIZON, &city().await?).await?;
    let inside = published_date(&CONFIGURED_HORIZON, &meetup, in_days(30)).await?;
    published_date(&CONFIGURED_HORIZON, &meetup, in_days(31)).await?;

    app.command(REBROADCAST_EVENTS).await.assert_successful();

    assert_eq!(CONFIGURED_HORIZON.sent(0, 31923), [event_d(&inside)]);

    Ok(())
}

rig!(REPUBLISH_HORIZON, republish_horizon_app, [ACCEPT]);

#[laravel::test(app = republish_horizon_app)]
async fn republish_resends_no_date_and_no_calendar_beyond_the_horizon(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let city = city().await?;
    let near = published_meetup(&REPUBLISH_HORIZON, &city).await?;
    let inside = published_date(&REPUBLISH_HORIZON, &near, in_days(364)).await?;
    published_date(&REPUBLISH_HORIZON, &near, in_days(366)).await?;
    published_date(&REPUBLISH_HORIZON, &near, in_days(4 * 365)).await?;
    let cancelled_near = published_date(&REPUBLISH_HORIZON, &near, in_days(20)).await?;
    let cancelled_far = published_date(&REPUBLISH_HORIZON, &near, in_days(2 * 365)).await?;
    cancel(&cancelled_near).await?;
    cancel(&cancelled_far).await?;
    let far_only = published_meetup(&REPUBLISH_HORIZON, &city).await?;
    published_date(&REPUBLISH_HORIZON, &far_only, in_days(366)).await?;

    // No fingerprint is stored yet, so `--changed` finds every date changed, and still sends only
    // those within the horizon; a run over every published record keeps to the same ones.
    let mut expected = [event_d(&inside), event_d(&cancelled_near)];
    expected.sort_unstable();
    for (run, args) in ["--changed --force --sleep=0", "--force --sleep=0"]
        .into_iter()
        .enumerate()
    {
        app.command(&format!("nostr:republish-calendar --model=MeetupEvent {args}"))
            .await
            .assert_successful();
        let mut sent = REPUBLISH_HORIZON.sent(0, 31923)[run * 2..].to_vec();
        sent.sort_unstable();
        assert_eq!(sent, expected, "{args}");
    }

    app.command("nostr:republish-calendar --model=Meetup --force --sleep=0")
        .await
        .assert_successful();
    assert_eq!(REPUBLISH_HORIZON.sent(0, 31924), [meetup_d(&near)]);

    Ok(())
}

rig!(REPUBLISH_AHEAD, republish_ahead_app, [ACCEPT]);

#[laravel::test(app = republish_ahead_app)]
async fn republish_keeps_to_what_lies_ahead(app: Application) -> laravel::Result<()> {
    let city = city().await?;
    let dormant = published_meetup(&REPUBLISH_AHEAD, &city).await?;
    published_date(&REPUBLISH_AHEAD, &dormant, in_days(-7)).await?;
    let active = published_meetup(&REPUBLISH_AHEAD, &city).await?;
    published_date(&REPUBLISH_AHEAD, &active, in_days(-7)).await?;
    let upcoming = published_date(&REPUBLISH_AHEAD, &active, in_days(7)).await?;

    app.command("nostr:republish-calendar --force --sleep=0")
        .await
        .assert_successful();

    // No past date, and no calendar of a meetup that has nothing ahead.
    let sent: Vec<String> = REPUBLISH_AHEAD.events(0).iter().map(d_tag).collect();
    assert_eq!(sent, [event_d(&upcoming), meetup_d(&active)]);

    Ok(())
}

// --- nostr:rebroadcast-calendar ---------------------------------------------------------------

rig!(PAST, past_app, [ACCEPT, ACCEPT]);

#[laravel::test(app = past_app)]
async fn rebroadcast_never_sends_or_asks_for_a_past_or_cancelled_date(app: Application) -> laravel::Result<()> {
    let city = city().await?;
    let meetup = published_meetup(&PAST, &city).await?;
    published_date(&PAST, &meetup, in_days(-1)).await?;
    let cancelled = published_meetup(&PAST, &city).await?;
    let date = published_date(&PAST, &cancelled, in_days(7)).await?;
    cancel(&date).await?;

    app.command("nostr:rebroadcast-calendar --force --sleep=0 --limit=0")
        .await
        .assert_successful();

    for relay in 0..2 {
        assert!(PAST.events(relay).is_empty());
        assert!(PAST.relay(relay).filters().is_empty());
    }

    Ok(())
}

rig!(FORWARD, forward_app, [ACCEPT, ACCEPT, DEAD]);

#[laravel::test(app = forward_app)]
async fn rebroadcast_forwards_the_held_copy_unchanged_to_the_relays_that_lack_it(
    app: Application,
) -> laravel::Result<()> {
    let date = published_date(&FORWARD, &published_meetup(&FORWARD, &city().await?).await?, in_days(7)).await?;
    // A first run finds both readable relays empty and signs the current version for them.
    app.command(REBROADCAST_EVENTS).await.assert_successful();
    let copy = FORWARD.relay(0).published().pop().unwrap();
    assert_eq!(FORWARD.relay(1).published(), std::slice::from_ref(&copy));

    // The first relay holds it now, the second still lacks it, the third cannot be read.
    FORWARD.relay(0).hold(vec![copy.clone()]);
    app.command(REBROADCAST_EVENTS).await.assert_successful();

    // Same id, signature and `created_at`: nothing was re-signed.
    assert_eq!(FORWARD.relay(0).published().len(), 1);
    assert_eq!(FORWARD.relay(1).published(), [copy.clone(), copy]);
    assert_eq!(FORWARD.asked(1), [event_d(&date), event_d(&date)]);

    Ok(())
}

rig!(NEWER, newer_app, [ACCEPT, ACCEPT, ACCEPT]);

#[laravel::test(app = newer_app)]
async fn rebroadcast_signs_one_event_newer_than_every_copy_when_none_is_current(
    app: Application,
) -> laravel::Result<()> {
    let date = published_date(&NEWER, &published_meetup(&NEWER, &city().await?).await?, in_days(7)).await?;
    let stale_at = later(5.minutes()).as_second();
    let stale = signed_with_tags(
        &NEWER.key,
        31923,
        stale_at,
        &[vec!["d".to_owned(), event_d(&date)]],
        "outdated text",
    );
    NEWER.relay(0).hold(vec![stale.clone()]);

    app.command(REBROADCAST_EVENTS).await.assert_successful();

    let sent: Vec<Vec<Event>> = (0..3).map(|relay| NEWER.events(relay)).collect();
    assert_eq!(sent[0].len(), 1);
    assert!(sent.iter().all(|events| *events == sent[0]));
    // An older copy must not win on any relay: one second past the newest seen.
    assert_ne!(Value::String(sent[0][0].id.clone()), stale["id"]);
    assert_eq!(sent[0][0].created_at, stale_at + 1);
    assert_ne!(sent[0][0].content, "outdated text");

    Ok(())
}

rig!(FORGED, forged_app, [ACCEPT, ACCEPT, ACCEPT]);

#[laravel::test(app = forged_app)]
async fn rebroadcast_does_not_count_a_copy_that_fails_verification(app: Application) -> laravel::Result<()> {
    published_date(&FORGED, &published_meetup(&FORGED, &city().await?).await?, in_days(7)).await?;
    app.command(REBROADCAST_EVENTS).await.assert_successful();
    let copy = FORGED.relay(0).published().pop().unwrap();
    let mut forged = copy.clone();
    forged["content"] = Value::from("tampered");
    FORGED.relay(0).hold(vec![forged]);
    FORGED.relay(1).hold(vec![copy.clone()]);
    FORGED.relay(2).hold(vec![copy.clone()]);

    app.command(REBROADCAST_EVENTS).await.assert_successful();

    assert_eq!(FORGED.relay(0).published(), [copy.clone(), copy]);
    assert_eq!(FORGED.relay(1).published().len(), 1);
    assert_eq!(FORGED.relay(2).published().len(), 1);

    Ok(())
}

rig!(CALENDARS, calendars_app, [ACCEPT]);

#[laravel::test(app = calendars_app)]
async fn rebroadcast_sends_calendars_only_for_meetups_with_a_near_date_soonest_first(
    app: Application,
) -> laravel::Result<()> {
    app.freeze_second();
    let city = city().await?;
    let past_only = published_meetup(&CALENDARS, &city).await?;
    published_date(&CALENDARS, &past_only, in_days(-7)).await?;
    let far_only = published_meetup(&CALENDARS, &city).await?;
    published_date(&CALENDARS, &far_only, in_days(366)).await?;
    let in_autumn = published_meetup(&CALENDARS, &city).await?;
    published_date(&CALENDARS, &in_autumn, in_days(300)).await?;
    let next_week = published_meetup(&CALENDARS, &city).await?;
    published_date(&CALENDARS, &next_week, in_days(200)).await?;
    published_date(&CALENDARS, &next_week, in_days(7)).await?;
    let next_month = published_meetup(&CALENDARS, &city).await?;
    published_date(&CALENDARS, &next_month, in_days(30)).await?;

    app.command(REBROADCAST_MEETUPS).await.assert_successful();

    let mut expected = vec![meetup_d(&next_week), meetup_d(&next_month), meetup_d(&in_autumn)];
    assert_eq!(CALENDARS.sent(0, 31924), expected);
    // A filter's `#d` values are a set; nostr serialises them sorted, the PHP reader in walk order.
    let mut asked = CALENDARS.asked(0);
    asked.sort_unstable();
    expected.sort_unstable();
    assert_eq!(asked, expected);

    Ok(())
}

rig!(BY_START, by_start_app, [ACCEPT]);

#[laravel::test(app = by_start_app)]
async fn rebroadcast_walks_by_start_from_where_the_last_run_stopped(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let meetup = published_meetup(&BY_START, &city().await?).await?;
    // Numbered in another order than they start.
    let third = published_date(&BY_START, &meetup, in_days(90)).await?;
    let first = published_date(&BY_START, &meetup, in_days(3)).await?;
    let second = published_date(&BY_START, &meetup, in_days(40)).await?;
    published_date(&BY_START, &meetup, later(365.days().seconds(1))).await?;
    let run = "nostr:rebroadcast-calendar --model=MeetupEvent --force --sleep=0 --limit=2";

    app.command(run).await.assert_successful();
    assert_eq!(BY_START.sent(0, 31923), [event_d(&first), event_d(&second)]);

    // On from the cursor, and over again at the nearest.
    app.command(run).await.assert_successful();
    assert_eq!(BY_START.sent(0, 31923)[2..], [event_d(&third), event_d(&first)]);

    Ok(())
}

rig!(PER_RELAY, per_relay_app, [ACCEPT, ACCEPT]);

#[laravel::test(app = per_relay_app)]
async fn rebroadcast_offers_one_relay_no_more_than_the_per_relay_cap(app: Application) -> laravel::Result<()> {
    let meetup = published_meetup(&PER_RELAY, &city().await?).await?;
    for day in 1..=3 {
        published_date(&PER_RELAY, &meetup, in_days(day)).await?;
    }

    app.command("nostr:rebroadcast-calendar --model=MeetupEvent --force --sleep=0 --per-relay=2")
        .await
        .assert_successful();

    assert_eq!(PER_RELAY.events(0).len(), 2);
    assert_eq!(PER_RELAY.events(1).len(), 2);

    Ok(())
}

rig!(DRY_RUN, dry_run_app, [ACCEPT, ACCEPT, ACCEPT]);

#[laravel::test(app = dry_run_app)]
async fn rebroadcast_without_force_reads_and_reports_but_sends_nothing(app: Application) -> laravel::Result<()> {
    published_date(&DRY_RUN, &published_meetup(&DRY_RUN, &city().await?).await?, in_days(7)).await?;
    app.command(REBROADCAST_EVENTS).await.assert_successful();
    let copy = DRY_RUN.relay(0).published().pop().unwrap();
    DRY_RUN.relay(0).hold(vec![copy]);

    let result = app.command("nostr:rebroadcast-calendar --model=MeetupEvent").await;

    result.assert_successful();
    assert!(
        output(&result).contains("Nothing was sent. 2 event copies are missing"),
        "{result:?}"
    );
    for relay in 0..3 {
        assert_eq!(DRY_RUN.events(relay).len(), 1);
        assert_eq!(DRY_RUN.relay(relay).filters().len(), 2);
    }

    Ok(())
}

rig!(UNREADABLE, unreadable_app, [DEAD, DEAD]);

#[laravel::test(app = unreadable_app)]
async fn rebroadcast_fails_when_no_relay_can_be_read(app: Application) -> laravel::Result<()> {
    published_date(
        &UNREADABLE,
        &published_meetup(&UNREADABLE, &city().await?).await?,
        in_days(7),
    )
    .await?;

    let result = app.command(REBROADCAST_EVENTS).await;

    assert_eq!(result.exit_code(), 1, "{result:?}");

    Ok(())
}

rig!(BEGAN, began_app, [ACCEPT, ACCEPT]);

#[laravel::test(app = began_app)]
async fn rebroadcast_does_not_send_a_date_that_began_while_the_relays_were_read(
    app: Application,
) -> laravel::Result<()> {
    app.freeze_time();
    let meetup = published_meetup(&BEGAN, &city().await?).await?;
    published_date(&BEGAN, &meetup, later(30.seconds())).await?;
    let relay = BEGAN.relay(0);
    relay.hold_answers_to("REQ");

    let (result, ()) = tokio::join!(app.command(REBROADCAST_EVENTS).into_future(), async {
        relay.received("REQ").await;
        app.travel(60.seconds());
        relay.release();
    });

    result.assert_successful();
    // Selected as upcoming, past by the time it would leave: the last gate holds.
    for relay in 0..2 {
        assert_eq!(BEGAN.relay(relay).filters().len(), 1);
        assert!(BEGAN.events(relay).is_empty());
    }

    Ok(())
}

rig!(MOVED_DATE, moved_date_app, [ACCEPT]);

#[laravel::test(app = moved_date_app)]
async fn rebroadcast_does_not_send_a_date_moved_beyond_the_horizon_while_the_relays_were_read(
    app: Application,
) -> laravel::Result<()> {
    let meetup = published_meetup(&MOVED_DATE, &city().await?).await?;
    let stays = published_date(&MOVED_DATE, &meetup, in_days(10)).await?;
    let moved = published_date(&MOVED_DATE, &meetup, in_days(20)).await?;
    let relay = MOVED_DATE.relay(0);
    relay.hold_answers_to("REQ");

    let (result, moving) = tokio::join!(app.command(REBROADCAST_EVENTS).into_future(), async {
        relay.received("REQ").await;
        let moving = move_beyond_the_horizon(&moved).await;
        relay.release();
        moving
    });

    moving?;
    result.assert_successful();
    assert!(MOVED_DATE.asked(0).contains(&event_d(&moved)));
    assert_eq!(MOVED_DATE.sent(0, 31923), [event_d(&stays)]);

    Ok(())
}

rig!(MOVED_CALENDAR, moved_calendar_app, [ACCEPT]);

#[laravel::test(app = moved_calendar_app)]
async fn rebroadcast_does_not_send_a_calendar_whose_only_near_date_was_moved_beyond_the_horizon_during_the_reads(
    app: Application,
) -> laravel::Result<()> {
    let city = city().await?;
    let keeps = published_meetup(&MOVED_CALENDAR, &city).await?;
    published_date(&MOVED_CALENDAR, &keeps, in_days(10)).await?;
    let loses = published_meetup(&MOVED_CALENDAR, &city).await?;
    let moved = published_date(&MOVED_CALENDAR, &loses, in_days(20)).await?;
    let relay = MOVED_CALENDAR.relay(0);
    relay.hold_answers_to("REQ");

    let (result, moving) = tokio::join!(app.command(REBROADCAST_MEETUPS).into_future(), async {
        relay.received("REQ").await;
        let moving = move_beyond_the_horizon(&moved).await;
        relay.release();
        moving
    });

    moving?;
    result.assert_successful();
    assert!(MOVED_CALENDAR.asked(0).contains(&meetup_d(&loses)));
    assert_eq!(MOVED_CALENDAR.sent(0, 31924), [meetup_d(&keeps)]);

    Ok(())
}

rig!(OVERLAP, overlap_app, [ACCEPT]);

/// A rebroadcast's read of the relays: a `REQ` for calendar events or calendars.
fn is_calendar_read(frame: &Value) -> bool {
    frame[0] == "REQ"
        && frame[2]["kinds"]
            .as_array()
            .is_some_and(|kinds| kinds.iter().any(|kind| kind == 31923 || kind == 31924))
}

/// The PHP schedule's `withoutOverlapping()` on the rebroadcast, through `schedule:run` itself.
#[laravel::test(app = overlap_app)]
async fn a_scheduled_rebroadcast_does_not_start_while_a_run_holds_its_lock(app: Application) -> laravel::Result<()> {
    app.travel_to(Timestamp::from_second(1_796_904_600)?); // 2026-12-10 12:10:00 UTC, a rebroadcast minute
    let meetup = published_meetup(&OVERLAP, &city().await?).await?;
    published_date(&OVERLAP, &meetup, in_days(7)).await?;
    let relay = OVERLAP.relay(0);
    relay.hold_answers_where(is_calendar_read);
    let calendar_reads = || relay.frames().iter().filter(|frame| is_calendar_read(frame)).count();

    let (_, during_first) = tokio::join!(app.command("schedule:run").into_future(), async {
        relay.received_where(is_calendar_read).await;
        // Without the lock this run's read would be held as well, until the reader's timeout.
        app.command("schedule:run").await;
        let reads = calendar_reads();
        relay.release();
        reads
    });

    assert_eq!(during_first, 1, "a second run in the same minute read the relays");

    Ok(())
}
