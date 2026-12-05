use app::models::{City, Meetup, MeetupEvent, Permission, PersonalAccessToken, Role, User};
use app::testing::portal_country;
use laravel::db;
use laravel::hash::PasswordHash;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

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
    for blank in ["", "   "] {
        app.put("/de/settings/profile")
            .acting_as(&user)
            .from(&page)
            .form([("name", blank)])
            .await
            .assert_redirect_back_with_errors(&["name"]);
    }
    assert_eq!(User::find(user.id).await?.unwrap().name, "Satoshi");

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

async fn user_without_password() -> laravel::Result<User> {
    User::factory()
        .state(|user, _| user.password(None::<PasswordHash>))
        .create()
        .await
}

/// `DeleteUserTest`: the word confirms in either language, trimmed and in any case; a password never did again.
#[laravel::test]
async fn the_account_is_deleted_once_the_confirmation_word_is_typed(app: Application) -> laravel::Result<()> {
    portal_country().await?;
    for (lang_country, typed) in [
        ("en-US", "DELETE"),
        ("en-US", "  delete "),
        ("de-DE", "löschen"),
        ("de-DE", "DELETE"),
    ] {
        let user = user_without_password().await?;

        app.delete("/de/settings/profile")
            .acting_as(&user)
            .with_session(json!({ "lang_country": lang_country, "locale": &lang_country[..2] }))
            .form([("confirmation", typed)])
            .await
            .assert_status(302)
            .assert_header("location", laravel::config().app.url.trim_end_matches('/'))
            .assert_guest();
        assert!(
            User::find(user.id).await?.is_none(),
            "{typed:?} in {lang_country} deletes the account"
        );
    }

    // A password nobody types (the factory's) is no longer asked for either.
    let user = User::factory().create().await?;
    app.delete("/de/settings/profile")
        .acting_as(&user)
        .form([("confirmation", "DELETE")])
        .await
        .assert_status(302)
        .assert_guest();
    assert!(User::find(user.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn the_account_stays_without_the_confirmation_word(app: Application) -> laravel::Result<()> {
    portal_country().await?;
    let user = User::factory().create().await?;
    let page = url("de/settings/profile");

    for form in [
        [("confirmation", "")],
        [("confirmation", "yes")],
        [("password", "password")],
    ] {
        app.delete("/de/settings/profile")
            .acting_as(&user)
            .from(&page)
            .form(form)
            .await
            .assert_redirect_back_with_errors(&["confirmation"]);
    }
    app.delete("/de/settings/profile")
        .acting_as(&user)
        .from(&page)
        .form([("confirmation", "yes")])
        .await
        .assert_invalid_messages(&[("confirmation", "Bitte geben Sie zur Bestätigung LÖSCHEN ein.")]);
    assert!(User::find(user.id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn deleting_the_account_keeps_its_content_without_a_creator(app: Application) -> laravel::Result<()> {
    portal_country().await?;
    let user = user_without_password().await?;
    let city = create!(City::factory() { created_by: user.id }).await?;
    let meetup = create!(Meetup::factory() { city: &city, created_by: user.id }).await?;
    let event = create!(MeetupEvent::factory() { meetup: &meetup, created_by: user.id }).await?;

    app.delete("/de/settings/profile")
        .acting_as(&user)
        .form([("confirmation", "DELETE")])
        .await
        .assert_guest();

    assert_eq!(City::find(city.id).await?.expect("the city stays").created_by, None);
    assert_eq!(
        Meetup::find(meetup.id).await?.expect("the meetup stays").created_by,
        None
    );
    assert_eq!(
        MeetupEvent::find(event.id).await?.expect("the event stays").created_by,
        None
    );

    Ok(())
}

const OAUTH_CLIENT: &str = "9a7f3c4e-0000-4000-8000-000000000001";

async fn seed_credentials(
    user: &User,
    suffix: &str,
    badge: i32,
    role: &Role,
    permission: &Permission,
) -> laravel::Result<()> {
    let id = user.id;
    let access = format!("at-{suffix}");
    let refresh = format!("rt-{suffix}");
    let code = format!("ac-{suffix}");
    let device = format!("dc-{suffix}");
    let user_code = format!("UC-{suffix}");
    let session = format!("sess-{suffix}");

    create!(PersonalAccessToken::factory() { tokenable: user, token: PersonalAccessToken::hash(suffix) }).await?;
    db::query!(
        "INSERT INTO oauth_access_tokens (id, user_id, client_id, revoked)
         VALUES ({access}, {id}, {OAUTH_CLIENT}::uuid, false)"
    )
    .insert()
    .await?;
    db::query!("INSERT INTO oauth_refresh_tokens (id, access_token_id, revoked) VALUES ({refresh}, {access}, false)")
        .insert()
        .await?;
    db::query!(
        "INSERT INTO oauth_auth_codes (id, user_id, client_id, revoked) VALUES ({code}, {id}, {OAUTH_CLIENT}::uuid, false)"
    )
    .insert()
    .await?;
    db::query!(
        "INSERT INTO oauth_device_codes (id, user_id, client_id, user_code, scopes, revoked)
         VALUES ({device}, {id}, {OAUTH_CLIENT}::uuid, {user_code}, '[]', false)"
    )
    .insert()
    .await?;
    db::query!("INSERT INTO sessions (id, user_id, payload, last_activity) VALUES ({session}, {id}, '', 0)")
        .insert()
        .await?;
    app::login::record_login_key(&suffix[..1].repeat(64), id).await?;
    db::query!("INSERT INTO user_badges (user_id, badge_id) VALUES ({id}, {badge})")
        .insert()
        .await?;
    user.roles().attach(role).await?;
    user.permissions().attach(permission).await?;

    Ok(())
}

async fn credential_counts(user: &User, suffix: &str) -> laravel::Result<Vec<(&'static str, u64)>> {
    let mut counts = vec![
        ("personal_access_tokens", PersonalAccessToken::of(user).count().await?),
        (
            "oauth_refresh_tokens",
            db::table("oauth_refresh_tokens")
                .filter(db::col("id").eq(format!("rt-{suffix}")))
                .count()
                .await?,
        ),
    ];
    for table in [
        "oauth_access_tokens",
        "oauth_auth_codes",
        "oauth_device_codes",
        "sessions",
        "login_keys",
        "user_badges",
    ] {
        counts.push((
            table,
            db::table(table).filter(db::col("user_id").eq(user.id)).count().await?,
        ));
    }
    for table in ["model_has_roles", "model_has_permissions"] {
        counts.push((
            table,
            db::table(table)
                .filter(db::col("model_type").eq(User::MORPH_TYPE) & db::col("model_id").eq(user.id))
                .count()
                .await?,
        ));
    }

    Ok(counts)
}

/// b6d7976: the user menu shows the short npub and copies the full one; anything but an npub is none.
#[laravel::test]
async fn the_user_menu_carries_the_npub_of_the_signed_in_user(app: Application) -> laravel::Result<()> {
    portal_country().await?;
    let npub = format!("npub1{}wxyz", "q".repeat(54));
    let with_npub = create!(User::factory() { nostr: Some(npub.clone()) }).await?;
    let lightning_only = User::factory().create().await?;
    let hex_key = create!(User::factory() { nostr: "deadbeef" }).await?;

    app.get("/de/settings/profile")
        .acting_as(&with_npub)
        .await
        .assert_inertia()
        .equals("auth.user.npub", npub.as_str())
        .equals("auth.user.short_npub", "npub1qqqq…wxyz");
    for user in [&lightning_only, &hex_key] {
        app.get("/de/settings/profile")
            .acting_as(user)
            .await
            .assert_inertia()
            .equals("auth.user.npub", Value::Null)
            .equals("auth.user.short_npub", Value::Null);
    }

    Ok(())
}

/// 667caec: no foreign key ties these tables to `users`, so nothing cascades on its own. Roles and
/// permissions go too, as spatie's HasRoles and HasPermissions detach them on `deleting`.
#[laravel::test]
async fn deleting_the_account_removes_its_credentials_and_keeps_everyone_elses(
    app: Application,
) -> laravel::Result<()> {
    portal_country().await?;
    let badge = db::query!("INSERT INTO badges (name, level) VALUES ('Pleb', 1) RETURNING id")
        .scalar::<i32>()
        .await?
        .expect("a badge id");
    let role = create!(Role::factory() { name: Role::MEETUP_STEWARD }).await?;
    let permission = Permission::factory().create().await?;
    let other = User::factory().create().await?;
    seed_credentials(&other, "kept", badge, &role, &permission).await?;
    let user = User::factory().create().await?;
    seed_credentials(&user, "gone", badge, &role, &permission).await?;
    let (morph_type, user_id) = (User::MORPH_TYPE, user.id);
    db::query!(
        "INSERT INTO blind_indexes (indexable_type, indexable_id, name, value)
         VALUES ({morph_type}, {user_id}, 'public_key_index', 'abc')"
    )
    .insert()
    .await?;

    app.delete("/de/settings/profile")
        .acting_as(&user)
        .form([("confirmation", "DELETE")])
        .await
        .assert_guest();

    for (table, count) in credential_counts(&user, "gone").await? {
        assert_eq!(count, 0, "{table} of the deleted account");
    }
    for (table, count) in credential_counts(&other, "kept").await? {
        assert_eq!(count, 1, "{table} of the other account");
    }
    let blind_indexes = db::table("blind_indexes")
        .filter(db::col("indexable_type").eq(morph_type) & db::col("indexable_id").eq(user_id))
        .count()
        .await?;
    assert_eq!(
        blind_indexes, 0,
        "the blind indexes go with the account, as spatie's deleting hook did"
    );

    Ok(())
}

/// `ProfileTest`: the npub on the profile, and the way to connect one for an account without.
#[laravel::test]
async fn the_profile_shows_the_npub_or_the_way_to_connect_one(app: Application) -> laravel::Result<()> {
    portal_country().await?;
    let npub = format!("npub1{}wxyz", "q".repeat(54));
    let with_npub = create!(User::factory() { nostr: Some(npub.clone()) }).await?;
    let without = User::factory().create().await?;

    app.get("/de/settings/profile")
        .acting_as(&with_npub)
        .await
        .assert_inertia()
        .component("Settings/Profile")
        .equals("npub", npub.as_str());
    app.get("/de/settings/profile")
        .acting_as(&without)
        .await
        .assert_inertia()
        .component("Settings/Profile")
        .equals("npub", Value::Null)
        .equals("nav.linkIdentity", url("de/settings/link-identity"));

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
