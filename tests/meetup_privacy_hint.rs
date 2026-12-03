use app::models::{Meetup, User};
use laravel::testing::prelude::*;
use serde_json::Value;

fn app_url(path: &str) -> String {
    format!("{}/{path}", laravel::config().app.url.trim_end_matches('/'))
}

#[laravel::test]
async fn leaders_see_the_hint_until_they_dismiss_it(app: Application) -> laravel::Result<()> {
    let leader = User::factory().create().await?;
    let member = User::factory().create().await?;
    let meetup = Meetup::factory().create().await?;
    meetup.leaders().attach(&leader).await?;
    meetup.add_member(&member).await?;

    app.get("/de/settings/profile")
        .acting_as(&leader)
        .await
        .assert_inertia()
        .equals("meetupPrivacyHint.dismissUrl", app_url("meetup-privacy-hint"));
    // A member who leads nothing never sees it.
    app.get("/de/settings/profile")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("meetupPrivacyHint", Value::Null);

    app.delete("/meetup-privacy-hint")
        .acting_as(&leader)
        .from(&app_url("de/settings/profile"))
        .await
        .assert_redirect_back();
    let dismissed = User::find(leader.id).await?.unwrap();
    assert!(dismissed.meetup_privacy_hint_dismissed_at.is_some());
    // `acting_as` sends the model as given; a session reloads the user on every request.
    app.get("/de/settings/profile")
        .acting_as(&dismissed)
        .await
        .assert_inertia()
        .equals("meetupPrivacyHint", Value::Null);

    Ok(())
}

#[laravel::test]
async fn guests_cannot_dismiss_the_hint(app: Application) -> laravel::Result<()> {
    app.delete("/meetup-privacy-hint")
        .await
        .assert_redirect_to(app_url("login"));

    Ok(())
}
