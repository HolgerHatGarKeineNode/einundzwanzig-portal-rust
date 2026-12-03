use app::login::merge;
use app::models::{
    Course, Meetup, MeetupEvent, MergeAudit, PersonalAccessToken, ProjectProposal, Tag, User, Vote, WebhookSubscription,
};
use laravel::Application;
use laravel::db::{self, col, values};
use laravel::model::create;

/// A key for the encrypted `public_key` column the merge copies.
fn app() -> Application {
    app::testing::configure()
        .with_env(
            "CIPHERSWEET_KEY",
            "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
        )
        .create()
}

async fn rows(table: &str, column: &str, user_id: i64) -> laravel::Result<u64> {
    db::table(table).filter(col(column).eq(user_id)).count().await
}

#[laravel::test(app = app)]
async fn leadership_ownership_and_identity_move_to_the_survivor(_app: Application) -> laravel::Result<()> {
    let key = format!("deadbeef{}", "0".repeat(56));
    let mut survivor = create!(User::factory() { nostr: Some("npub1survivor") }).await?;
    let loser = User::create_for_login("loser@example.com", Some(&key), None).await?;
    let meetup = create!(Meetup::factory() { created_by: Some(loser.id) }).await?;
    meetup.leaders().attach(&loser).await?;
    let loser_id = loser.id;

    let audit = merge::merge(&mut survivor, loser, "npub1survivor", "lightning_into_nostr", None).await?;

    let meetup = Meetup::find(meetup.id).await?.unwrap();
    let survivor = User::find(survivor.id).await?.unwrap();
    assert_eq!(meetup.created_by, Some(survivor.id));
    assert!(meetup.is_leader(&survivor).await?);
    assert_eq!(survivor.public_key_plaintext().await?.as_deref(), Some(key.as_str()));
    assert_eq!(survivor.nostr.as_deref(), Some("npub1survivor"));
    assert_eq!(
        User::find_by_public_key(&key).await?.map(|user| user.id),
        Some(survivor.id)
    );
    assert!(User::find(loser_id).await?.is_none());
    assert_eq!(
        rows("blind_indexes", "indexable_id", loser_id).await?,
        0,
        "the loser's blind indexes go with it"
    );

    let audit = MergeAudit::find(audit.id).await?.unwrap();
    assert_eq!((audit.survivor_id, audit.loser_id), (survivor.id, Some(loser_id)));
    assert_eq!(audit.direction, "lightning_into_nostr");
    assert_eq!(audit.moved_counts["meetup_user"], 1);
    assert_eq!(audit.moved_counts["created_by:meetups"], 1);
    assert_eq!(audit.moved_counts["user_id:orange_pills"], 0);
    assert_eq!(audit.loser_snapshot["public_key"], "[redacted]");
    assert_eq!(audit.loser_snapshot["email"], "[redacted]");
    assert!(audit.loser_snapshot.get("password").is_none());
    let created_at = audit.loser_snapshot["created_at"].as_str().unwrap();
    assert!(
        created_at.ends_with(".000000Z") && created_at.contains('T'),
        "{created_at}"
    );

    Ok(())
}

#[laravel::test(app = app)]
async fn a_shared_meetup_keeps_the_leadership_of_either_account(_app: Application) -> laravel::Result<()> {
    let mut survivor = User::factory().create().await?;
    let loser = User::factory().create().await?;
    let meetup = Meetup::factory().create().await?;
    meetup.users().attach(&survivor).await?;
    meetup.leaders().attach(&loser).await?;
    let loser_id = loser.id;

    merge::merge(&mut survivor, loser, "x", "link", None).await?;

    assert!(meetup.is_leader(&survivor).await?);
    assert_eq!(rows("meetup_user", "user_id", loser_id).await?, 0);
    assert_eq!(rows("meetup_user", "user_id", survivor.id).await?, 1);

    Ok(())
}

#[laravel::test(app = app)]
async fn records_and_votes_move_and_a_double_vote_counts_once(_app: Application) -> laravel::Result<()> {
    let mut survivor = User::factory().create().await?;
    let loser = User::factory().create().await?;
    let course = create!(Course::factory() { created_by: Some(loser.id) }).await?;
    let both = ProjectProposal::factory().create().await?;
    let only_loser = ProjectProposal::factory().create().await?;
    create!(Vote::factory() { user_id: survivor.id, project_proposal_id: both.id }).await?;
    create!(Vote::factory() { user_id: loser.id, created_by: Some(loser.id), project_proposal_id: both.id }).await?;
    create!(Vote::factory() { user_id: loser.id, project_proposal_id: only_loser.id }).await?;

    merge::merge(&mut survivor, loser, "x", "link", None).await?;

    assert_eq!(Course::find(course.id).await?.unwrap().created_by, Some(survivor.id));
    let survivor_votes = |proposal: i64| {
        Vote::query()
            .filter(Vote::user_id.eq(survivor.id) & Vote::project_proposal_id.eq(proposal))
            .count()
    };
    assert_eq!(survivor_votes(both.id).await?, 1);
    assert_eq!(survivor_votes(only_loser.id).await?, 1);

    Ok(())
}

#[laravel::test(app = app)]
async fn rsvp_markers_are_rewritten_once_per_person(_app: Application) -> laravel::Result<()> {
    let mut survivor = User::factory().create().await?;
    let loser = User::factory().create().await?;
    let event = MeetupEvent::factory().create().await?;
    let attendees = serde_json::json!([format!("id_{}|Alice", survivor.id), format!("id_{}|Bob", loser.id)]);
    let maybe = serde_json::json!([format!("id_{}|Bob", loser.id)]);
    db::table("meetup_events")
        .filter(col("id").eq(event.id))
        .update(values! { attendees: attendees, might_attendees: maybe })
        .await?;
    let untouched = MeetupEvent::factory().create().await?;

    let audit = merge::merge(&mut survivor, loser, "x", "link", None).await?;

    let event = MeetupEvent::find(event.id).await?.unwrap();
    assert_eq!(
        event.attendees,
        Some(serde_json::json!([format!("id_{}|Alice", survivor.id)]))
    );
    assert_eq!(
        event.might_attendees,
        Some(serde_json::json!([format!("id_{}|Bob", survivor.id)]))
    );
    assert_eq!(
        MeetupEvent::find(untouched.id).await?.unwrap().attendees,
        untouched.attendees
    );
    assert_eq!(audit.moved_counts["rsvp"], 1);

    Ok(())
}

#[laravel::test(app = app)]
async fn the_survivors_identity_is_never_overwritten(_app: Application) -> laravel::Result<()> {
    let key = format!("ff{}", "0".repeat(62));
    let mut survivor = create!(User::factory() { nostr: Some("npub1keep") }).await?;
    let loser = User::create_for_login("loser@example.com", Some(&key), Some("npub1loser")).await?;

    merge::merge(&mut survivor, loser, "npub1keep", "lightning_into_nostr", None).await?;

    let survivor = User::find(survivor.id).await?.unwrap();
    assert_eq!(survivor.nostr.as_deref(), Some("npub1keep"));
    assert_eq!(survivor.public_key_plaintext().await?.as_deref(), Some(key.as_str()));

    Ok(())
}

#[laravel::test(app = app)]
async fn sessions_tokens_and_login_keys_of_the_loser_are_dropped(_app: Application) -> laravel::Result<()> {
    let mut survivor = User::factory().create().await?;
    let loser = User::factory().create().await?;
    let loser_id = loser.id;
    db::table("sessions")
        .insert(values! { id: "loser-session", user_id: loser_id, payload: "", last_activity: 0 })
        .await?;
    create!(PersonalAccessToken::factory() { tokenable: &loser }).await?;
    app::login::record_login_key(&"b".repeat(64), loser_id).await?;

    merge::merge(&mut survivor, loser, "x", "link", None).await?;

    assert_eq!(rows("sessions", "user_id", loser_id).await?, 0);
    assert_eq!(rows("login_keys", "user_id", loser_id).await?, 0);
    assert_eq!(rows("personal_access_tokens", "tokenable_id", loser_id).await?, 0);

    Ok(())
}

/// The foreign keys PHP's lists missed: the merge used to delete these rows or clear their author.
#[laravel::test(app = app)]
async fn the_tables_php_missed_move_to_the_survivor(_app: Application) -> laravel::Result<()> {
    let mut survivor = User::factory().create().await?;
    let loser = User::factory().create().await?;
    let loser_id = loser.id;
    let tag = create!(Tag::factory() { created_by: Some(loser_id) }).await?;
    let subscription = create!(WebhookSubscription::factory() { user_id: loser_id }).await?;
    db::table("api_changes")
        .insert(values! {
            resource: "meetup",
            resource_id: 1,
            action: "updated",
            payload: serde_json::json!({}),
            occurred_at: laravel::now().timestamp(),
            user_id: loser_id,
        })
        .await?;
    let shared = MeetupEvent::factory().create().await?;
    let only_loser = MeetupEvent::factory().create().await?;
    for (event, user) in [
        (shared.id, survivor.id),
        (shared.id, loser_id),
        (only_loser.id, loser_id),
    ] {
        db::table("meetup_event_rsvp_times")
            .insert(values! { meetup_event_id: event, user_id: user, answered_at: laravel::now().timestamp() })
            .await?;
    }
    db::table("meetup_event_nostr_rsvps")
        .insert(values! {
            meetup_event_id: shared.id,
            pubkey: "c".repeat(64),
            nostr_event_id: "d".repeat(64),
            d_tag: "d",
            status: "accepted",
            rsvp_created_at: 0,
            user_id: loser_id,
        })
        .await?;

    let audit = merge::merge(&mut survivor, loser, "x", "link", None).await?;

    assert_eq!(Tag::find(tag.id).await?.unwrap().created_by, Some(survivor.id));
    assert_eq!(
        WebhookSubscription::find(subscription.id).await?.unwrap().user_id,
        survivor.id
    );
    for table in ["api_changes", "meetup_event_nostr_rsvps"] {
        assert_eq!(rows(table, "user_id", survivor.id).await?, 1, "{table}");
    }
    assert_eq!(rows("meetup_event_rsvp_times", "user_id", survivor.id).await?, 2);
    assert_eq!(rows("meetup_event_rsvp_times", "user_id", loser_id).await?, 0);
    assert_eq!(audit.moved_counts["created_by:tags"], 1);
    assert_eq!(audit.moved_counts["user_id:webhook_subscriptions"], 1);
    assert_eq!(audit.moved_counts["meetup_event_rsvp_times"], 1);

    Ok(())
}

/// `teams.user_id` and `action_events.user_id` have no foreign key and no PHP handling; the merge
/// leaves them pointing at the deleted account, as PHP did.
#[laravel::test(app = app)]
async fn teams_and_action_events_are_known_leftovers(_app: Application) -> laravel::Result<()> {
    let mut survivor = User::factory().create().await?;
    let loser = User::factory().create().await?;
    let loser_id = loser.id;
    db::table("teams")
        .insert(values! { user_id: loser_id, name: "Personal", personal_team: true })
        .await?;
    db::table("action_events")
        .insert(values! {
            batch_id: "0".repeat(36),
            user_id: loser_id,
            name: "Update",
            actionable_type: "x",
            actionable_id: 1,
            target_type: "x",
            target_id: 1,
            model_type: "x",
            fields: "",
            exception: "",
        })
        .await?;

    merge::merge(&mut survivor, loser, "x", "link", None).await?;

    assert_eq!(rows("teams", "user_id", loser_id).await?, 1);
    assert_eq!(rows("action_events", "user_id", loser_id).await?, 1);

    Ok(())
}

/// Fail-closed: a repoint that fails halfway (after the memberships moved, before the audit)
/// rolls back the whole merge.
#[laravel::test(app = app)]
async fn a_failure_mid_merge_leaves_both_accounts_untouched(_app: Application) -> laravel::Result<()> {
    let mut survivor = User::factory().create().await?;
    let loser = create!(User::factory() { nostr: Some("npub1loser") }).await?;
    let loser_id = loser.id;
    let meetup = create!(Meetup::factory() { created_by: Some(loser_id) }).await?;
    meetup.leaders().attach(&loser).await?;
    let course = create!(Course::factory() { created_by: Some(loser_id) }).await?;
    db::table("sessions")
        .insert(values! { id: "loser-session", user_id: loser_id, payload: "", last_activity: 0 })
        .await?;
    db::query!(
        "CREATE FUNCTION merge_test_refuse() RETURNS trigger LANGUAGE plpgsql AS
            $$ BEGIN RAISE EXCEPTION 'injected repoint failure'; END $$"
    )
    .unprepared()
    .await?;
    db::query!(
        "CREATE TRIGGER merge_test_refuse BEFORE UPDATE ON courses FOR EACH ROW EXECUTE FUNCTION merge_test_refuse()"
    )
    .unprepared()
    .await?;

    let result = merge::merge(&mut survivor, loser, "npub1loser", "link", None).await;

    let error = result.expect_err("the injected failure fails the merge").to_string();
    assert!(error.contains("injected repoint failure"), "{error}");
    let loser = User::find(loser_id).await?.expect("the loser still exists");
    assert_eq!(loser.nostr.as_deref(), Some("npub1loser"));
    let survivor = User::find(survivor.id).await?.unwrap();
    assert_eq!(survivor.nostr, None);
    assert_eq!(Meetup::find(meetup.id).await?.unwrap().created_by, Some(loser_id));
    assert!(
        meetup.is_leader(&loser).await?,
        "the membership move, done before the failure, is undone"
    );
    assert_eq!(rows("meetup_user", "user_id", survivor.id).await?, 0);
    assert_eq!(Course::find(course.id).await?.unwrap().created_by, Some(loser_id));
    assert_eq!(rows("sessions", "user_id", loser_id).await?, 1);
    assert_eq!(MergeAudit::query().count().await?, 0);

    Ok(())
}
