use app::models::{PersonalAccessToken, User};
use app::testing::portal_country;
use laravel::hash::PasswordHash;
use laravel::testing::prelude::*;

fn url(path: &str) -> String {
    format!("{}/{path}", laravel::config().app.url.trim_end_matches('/'))
}

#[laravel::test]
async fn the_settings_pages_are_for_signed_in_users(app: Application) -> laravel::Result<()> {
    portal_country().await?;
    let user = User::factory().create().await?;
    for (path, component) in [
        ("/de/settings/profile", "Settings/Profile"),
        ("/de/settings/appearance", "Settings/Appearance"),
        ("/de/settings/password", "Settings/Password"),
        ("/de/settings/api-tokens", "Settings/ApiTokens"),
    ] {
        app.get(path)
            .await
            .assert_status(302)
            .assert_header("location", &url("login"));
        app.get(path)
            .acting_as(&user)
            .await
            .assert_inertia()
            .component(component)
            .equals("nav.profile", url("de/settings/profile"))
            .equals("nav.linkIdentity", url("de/settings/link-identity"));
    }

    Ok(())
}

#[laravel::test]
async fn the_profile_saves_the_name_and_a_valid_timezone(app: Application) -> laravel::Result<()> {
    portal_country().await?;
    let user = User::factory().create().await?;
    let page = url("de/settings/profile");

    app.put("/de/settings/profile")
        .acting_as(&user)
        .from(&page)
        .form([("name", "Satoshi"), ("email", "ignored@example.com")])
        .await
        .assert_redirect_back_without_errors();
    let saved = User::find(user.id).await?.unwrap();
    assert_eq!(saved.name, "Satoshi");
    assert_eq!(saved.email, user.email);

    app.put("/de/settings/profile")
        .acting_as(&user)
        .from(&page)
        .form([("name", "x".repeat(256))])
        .await
        .assert_redirect_back_with_errors(&["name"]);

    app.put("/de/settings/timezone")
        .acting_as(&user)
        .from(&page)
        .form([("timezone", "Europe/Vienna")])
        .await
        .assert_redirect_back_without_errors();
    assert_eq!(User::find(user.id).await?.unwrap().timezone, "Europe/Vienna");
    app.put("/de/settings/timezone")
        .acting_as(&user)
        .from(&page)
        .form([("timezone", "Mars/Olympus")])
        .await
        .assert_redirect_back_with_errors(&["timezone"]);

    Ok(())
}

#[laravel::test]
async fn deleting_the_account_needs_the_current_password(app: Application) -> laravel::Result<()> {
    portal_country().await?;
    let user = User::factory().create().await?;
    let blind_indexes = || {
        laravel::db::table("blind_indexes")
            .filter(
                laravel::db::col("indexable_type").eq(User::MORPH_TYPE) & laravel::db::col("indexable_id").eq(user.id),
            )
            .count()
    };
    laravel::db::table("blind_indexes")
        .insert(laravel::db::values! {
            indexable_type: User::MORPH_TYPE,
            indexable_id: user.id,
            name: "public_key_index",
            value: "abc",
        })
        .await?;
    let page = url("de/settings/profile");

    app.delete("/de/settings/profile")
        .acting_as(&user)
        .from(&page)
        .form([("password", "wrong")])
        .await
        .assert_redirect_back_with_errors(&["password"]);
    assert!(User::find(user.id).await?.is_some());

    app.delete("/de/settings/profile")
        .acting_as(&user)
        .form([("password", "password")])
        .await
        .assert_status(302)
        .assert_guest();
    assert!(User::find(user.id).await?.is_none());
    assert_eq!(
        blind_indexes().await?,
        0,
        "the blind indexes go with the account, as spatie's deleting hook did"
    );

    Ok(())
}

#[laravel::test]
async fn the_password_changes_with_the_current_one_and_a_confirmation(app: Application) -> laravel::Result<()> {
    portal_country().await?;
    let user = User::factory().create().await?;
    let page = url("de/settings/password");

    app.put("/de/settings/password")
        .acting_as(&user)
        .from(&page)
        .form([
            ("current_password", "wrong"),
            ("password", "new-secret"),
            ("password_confirmation", "other"),
        ])
        .await
        .assert_redirect_back_with_errors(&["current_password", "password"]);
    app.put("/de/settings/password")
        .acting_as(&user)
        .from(&page)
        .form([
            ("current_password", "password"),
            ("password", "new-secret"),
            ("password_confirmation", "new-secret"),
        ])
        .await
        .assert_redirect_back_without_errors();
    let changed = User::find(user.id).await?.unwrap();
    assert!(laravel::hash::check("new-secret", &changed.password.unwrap()).await);

    Ok(())
}

#[laravel::test]
async fn api_tokens_are_shown_once_listed_and_revoked_by_their_owner(app: Application) -> laravel::Result<()> {
    portal_country().await?;
    let user = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let page = url("de/settings/api-tokens");

    app.post("/de/settings/api-tokens")
        .acting_as(&user)
        .from(&page)
        .form([("name", "")])
        .await
        .assert_redirect_back_with_errors(&["name"]);
    let created = app
        .post("/de/settings/api-tokens")
        .acting_as(&user)
        .from(&page)
        .form([("name", "Sync")])
        .await;
    created.assert_redirect_back_without_errors();
    let token = PersonalAccessToken::of(&user)
        .first()
        .await?
        .expect("the token was issued");
    assert_eq!(token.name, "Sync");

    app.get("/de/settings/api-tokens")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("tokens", 1)
        .equals("tokens.0.name", "Sync")
        .equals("tokens.0.last_used_at", serde_json::Value::Null)
        .equals(
            "tokens.0.destroy_url",
            url(&format!("de/settings/api-tokens/{}", token.id)),
        );

    // Someone else's token stays.
    app.delete(format!("/de/settings/api-tokens/{}", token.id))
        .acting_as(&stranger)
        .from(&page)
        .await
        .assert_status(302);
    assert_eq!(PersonalAccessToken::of(&user).count().await?, 1);
    app.delete(format!("/de/settings/api-tokens/{}", token.id))
        .acting_as(&user)
        .from(&page)
        .await
        .assert_status(302);
    assert_eq!(PersonalAccessToken::of(&user).count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn the_password_page_says_when_an_account_has_no_password(app: Application) -> laravel::Result<()> {
    portal_country().await?;
    let with_password = User::factory().create().await?;
    let nostr_only = User::factory()
        .state(|user, _| user.password(None::<PasswordHash>))
        .create()
        .await?;

    app.get("/de/settings/password")
        .acting_as(&with_password)
        .await
        .assert_inertia()
        .component("Settings/Password")
        .equals("hasPassword", true);
    app.get("/de/settings/password")
        .acting_as(&nostr_only)
        .await
        .assert_inertia()
        .component("Settings/Password")
        .equals("hasPassword", false);

    Ok(())
}
