//! `nostr:relay-list`: the publishing key's NIP-65 and NIP-17 lists, replaced only with `--force`.
//! Every relay runs on 127.0.0.1.

mod fake_relay;

use std::sync::LazyLock;

use fake_relay::{Answer, FakeRelay, pubkey, signed_with_tags, test_key};
use k256::schnorr::SigningKey;
use laravel::testing::TestCommandResult;
use laravel::testing::prelude::*;
use serde_json::Value;

/// A list dated a little ahead of the clock, so the replacement has to be dated after it.
static AHEAD: LazyLock<i64> = LazyLock::new(|| {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    i64::try_from(now.as_secs()).unwrap() + 300
});

struct Rig {
    key: SigningKey,
    /// Holds the current 10002, which names only `dead`.
    directory: FakeRelay,
    dead: FakeRelay,
    fresh: FakeRelay,
}

impl Rig {
    fn new(created_at: i64) -> Self {
        let key = test_key();
        let dead = FakeRelay::answering(Answer::Accept);
        let fresh = FakeRelay::answering(Answer::Accept);
        let current = signed_with_tags(&key, 10002, created_at, &[vec!["r".to_owned(), dead.url.clone()]], "");
        let directory = FakeRelay::matching(vec![current]);

        Self {
            key,
            directory,
            dead,
            fresh,
        }
    }

    fn app(&self) -> Application {
        app::testing::configure()
            .with_env("NOSTR_PUBLISHER_NSEC", hex::encode(self.key.to_bytes()))
            .with_env("NOSTR_RELAYS", self.directory.url.clone())
            .create()
    }
}

static DRY_RUN: LazyLock<Rig> = LazyLock::new(|| Rig::new(*AHEAD));
static FORCED: LazyLock<Rig> = LazyLock::new(|| Rig::new(*AHEAD));
/// Dated far enough ahead that a replacement would be refused by relays capping `created_at`.
static FAR_AHEAD: LazyLock<Rig> = LazyLock::new(|| Rig::new(*AHEAD + 86_400));

fn dry_run_app() -> Application {
    DRY_RUN.app()
}

fn forced_app() -> Application {
    FORCED.app()
}

fn far_ahead_app() -> Application {
    FAR_AHEAD.app()
}

fn output(result: &TestCommandResult) -> String {
    format!("{}{}", result.output(), result.error_output())
}

#[laravel::test(app = dry_run_app)]
async fn without_force_it_shows_the_lists_and_publishes_nothing(app: Application) -> laravel::Result<()> {
    let result = app
        .command(&format!("nostr:relay-list --relay={}", DRY_RUN.fresh.url))
        .await;

    result.assert_successful();
    assert!(output(&result).contains(&DRY_RUN.dead.url), "{result:?}");
    for relay in [&DRY_RUN.directory, &DRY_RUN.dead, &DRY_RUN.fresh] {
        assert!(relay.published().is_empty());
    }

    Ok(())
}

#[laravel::test(app = forced_app)]
async fn with_force_the_new_lists_replace_the_old_on_every_relay_that_knew_them(
    app: Application,
) -> laravel::Result<()> {
    let fresh = &FORCED.fresh.url;
    app.command(&format!("nostr:relay-list --relay={fresh} --dm-relay={fresh} --force"))
        .await
        .assert_successful();

    for relay in [&FORCED.directory, &FORCED.dead, &FORCED.fresh] {
        let published = relay.published();
        let of_kind = |kind: u64| -> Vec<&Value> { published.iter().filter(|event| event["kind"] == kind).collect() };
        let [list] = of_kind(10002)[..] else {
            panic!("one kind 10002 each: {published:?}");
        };
        assert_eq!(list["pubkey"], pubkey(&FORCED.key));
        assert_eq!(list["tags"], serde_json::json!([["r", fresh]]));
        assert!(list["created_at"].as_i64() > Some(*AHEAD));
        let [dm] = of_kind(10050)[..] else {
            panic!("one kind 10050 each: {published:?}");
        };
        assert_eq!(dm["tags"], serde_json::json!([["relay", fresh]]));
    }

    Ok(())
}

#[laravel::test(app = far_ahead_app)]
async fn a_current_list_dated_far_ahead_stops_the_replacement(app: Application) -> laravel::Result<()> {
    let result = app
        .command(&format!("nostr:relay-list --relay={} --force", FAR_AHEAD.fresh.url))
        .await;

    assert_eq!(result.exit_code(), 1, "{result:?}");
    assert!(output(&result).contains("s ahead"), "{result:?}");
    for relay in [&FAR_AHEAD.directory, &FAR_AHEAD.dead, &FAR_AHEAD.fresh] {
        assert!(relay.published().is_empty());
    }

    Ok(())
}
