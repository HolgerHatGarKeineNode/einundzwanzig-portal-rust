use app::models::{User, WebhookSubscription};
use app::testing::portal_country;
use laravel::crypt;
use laravel::testing::prelude::*;

const HOOK: &str = "https://203.0.113.10/hook";

fn app_url(path: &str) -> String {
    format!("{}/{path}", laravel::config().app.url.trim_end_matches('/'))
}

#[laravel::test]
async fn the_settings_page_creates_edits_pauses_and_deletes_own_webhooks(app: Application) -> laravel::Result<()> {
    portal_country().await?;
    let owner = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let page = app_url("de/settings/webhooks");

    app.post("/de/settings/webhooks")
        .acting_as(&owner)
        .from(&page)
        .header("x-inertia", "true")
        .header("content-type", "application/json")
        .body(json!({ "url": "http://203.0.113.10/hook", "resources": [] }).to_string())
        .await
        .assert_redirect_back_with_errors(&["url", "resources"]);
    app.post("/de/settings/webhooks")
        .acting_as(&owner)
        .from(&page)
        .header("x-inertia", "true")
        .header("content-type", "application/json")
        .body(json!({ "url": HOOK, "resources": ["meetup"], "reveal_secret": true }).to_string())
        .await
        .assert_redirect_back_without_errors();
    let subscription = WebhookSubscription::query().first().await?.expect("created");
    assert_eq!(
        (
            subscription.user_id,
            subscription.reveal_secret,
            subscription.approved_at
        ),
        (owner.id, true, None)
    );

    app.get("/de/settings/webhooks")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .has_count("subscriptions", 1)
        .equals("subscriptions.0.status", "pending")
        .equals("subscriptions.0.secret", crypt::decrypt_string(&subscription.secret)?)
        .equals(
            "subscriptions.0.updateUrl",
            app_url(&format!("de/settings/webhooks/{}", subscription.id)),
        );

    let path = format!("/de/settings/webhooks/{}", subscription.id);
    app.put(&path)
        .acting_as(&stranger)
        .from(&page)
        .header("x-inertia", "true")
        .header("content-type", "application/json")
        .body(json!({ "url": HOOK, "resources": ["meetup-event"] }).to_string())
        .await
        .assert_not_found();
    app.put(&path)
        .acting_as(&owner)
        .from(&page)
        .header("x-inertia", "true")
        .header("content-type", "application/json")
        .body(json!({ "url": HOOK, "resources": ["meetup-event"], "reveal_secret": false }).to_string())
        .await
        .assert_session_has("status", "Webhook aktualisiert.");
    let saved = WebhookSubscription::find(subscription.id).await?.unwrap();
    assert_eq!(
        (saved.resources.0, saved.reveal_secret),
        (vec!["meetup-event".to_owned()], false)
    );

    app.put(format!("{path}/activity"))
        .acting_as(&stranger)
        .from(&page)
        .await
        .assert_not_found();
    assert!(WebhookSubscription::find(subscription.id).await?.unwrap().active);
    app.put(format!("{path}/activity"))
        .acting_as(&owner)
        .from(&page)
        .await
        .assert_status(302);
    assert!(!WebhookSubscription::find(subscription.id).await?.unwrap().active);

    app.delete(&path)
        .acting_as(&stranger)
        .from(&page)
        .await
        .assert_not_found();
    app.delete(&path)
        .acting_as(&owner)
        .from(&page)
        .await
        .assert_session_has("status", "Webhook gelöscht.");
    assert_eq!(WebhookSubscription::query().count().await?, 0);

    Ok(())
}
