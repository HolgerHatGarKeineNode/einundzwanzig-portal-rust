use app::board;
use app::models::{Country, User, WebhookSubscription};
use laravel::model::create;
use laravel::testing::prelude::*;

const HOOK: &str = "https://203.0.113.10/hook";

fn app_url(path: &str) -> String {
    format!("{}/{path}", laravel::config().app.url.trim_end_matches('/'))
}

#[laravel::test]
async fn only_the_board_reviews_webhooks(app: Application) -> laravel::Result<()> {
    create!(Country::factory() { code: "de" }).await?;
    let member = create!(User::factory() { nostr: board::MEMBERS[3] }).await?;
    let outsider = create!(User::factory() { nostr: "npub1notaboardmember" }).await?;
    let pending = create!(WebhookSubscription::factory() { url: HOOK }).await?;

    app.get("/de/admin/webhooks")
        .acting_as(&outsider)
        .await
        .assert_forbidden();
    app.post(format!("/de/admin/webhooks/{}/approval", pending.id))
        .acting_as(&outsider)
        .await
        .assert_forbidden();
    app.get("/xx/admin/webhooks")
        .acting_as(&member)
        .await
        .assert_not_found();
    app.get("/de/settings/webhooks")
        .acting_as(&outsider)
        .await
        .assert_inertia()
        .equals("auth.can.reviewWebhooks", false)
        .equals("auth.can.moderateTags", false);

    app.get("/de/admin/webhooks")
        .acting_as(&member)
        .await
        .assert_inertia()
        .component("Admin/Webhooks")
        .equals("auth.can.reviewWebhooks", true)
        // Every board member is a tag editor as well (`config/einundzwanzig.php`).
        .equals("auth.can.moderateTags", true)
        .has_count("pending", 1)
        .has_count("approved", 0)
        .equals(
            "pending.0.approvalUrl",
            app_url(&format!("de/admin/webhooks/{}/approval", pending.id)),
        );

    Ok(())
}

#[laravel::test]
async fn the_board_approves_rejects_and_withdraws(app: Application) -> laravel::Result<()> {
    create!(Country::factory() { code: "de" }).await?;
    let member = create!(User::factory() { nostr: board::MEMBERS[0] }).await?;
    let first = create!(WebhookSubscription::factory() { url: HOOK }).await?;
    let second = create!(WebhookSubscription::factory() { url: HOOK }).await?;
    let base = "/de/admin/webhooks";

    app.post(format!("{base}/{}/approval", first.id))
        .acting_as(&member)
        .await
        .assert_redirect_to(app_url("de/admin/webhooks"))
        .assert_session_has("status", "Webhook-Subscription freigegeben.");
    app.post(format!("{base}/{}/rejection", second.id))
        .acting_as(&member)
        .await
        .assert_session_has("status", "Webhook-Subscription abgelehnt.");
    // An approved request is no longer pending, so rejecting it changes nothing.
    app.post(format!("{base}/{}/rejection", first.id))
        .acting_as(&member)
        .await
        .assert_session_missing("status");
    let approved = WebhookSubscription::find(first.id).await?.unwrap();
    assert!(approved.approved_at.is_some() && approved.rejected_at.is_none());
    assert!(
        WebhookSubscription::find(second.id)
            .await?
            .unwrap()
            .rejected_at
            .is_some()
    );

    let mut paused = approved;
    paused.update().active(false).await?;
    app.get(base)
        .acting_as(&member)
        .await
        .assert_inertia()
        .has_count("pending", 0)
        .equals("approved.0.blocked.label", "Pausiert");

    app.delete(format!("{base}/{}/approval", first.id))
        .acting_as(&member)
        .await
        .assert_session_has("status", "Freigabe zurückgezogen.");
    assert!(
        WebhookSubscription::find(first.id)
            .await?
            .unwrap()
            .approved_at
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn an_outsider_neither_rejects_nor_withdraws(app: Application) -> laravel::Result<()> {
    create!(Country::factory() { code: "de" }).await?;
    let outsider = create!(User::factory() { nostr: "npub1notaboardmember" }).await?;
    let pending = create!(WebhookSubscription::factory() { url: HOOK }).await?;
    let approved = create!(WebhookSubscription::factory() { url: HOOK, approved_at: Some(laravel::now()) }).await?;

    app.post(format!("/de/admin/webhooks/{}/rejection", pending.id))
        .acting_as(&outsider)
        .await
        .assert_forbidden();
    app.delete(format!("/de/admin/webhooks/{}/approval", approved.id))
        .acting_as(&outsider)
        .await
        .assert_forbidden();

    assert!(
        WebhookSubscription::find(pending.id)
            .await?
            .unwrap()
            .rejected_at
            .is_none()
    );
    assert!(
        WebhookSubscription::find(approved.id)
            .await?
            .unwrap()
            .approved_at
            .is_some()
    );

    Ok(())
}
