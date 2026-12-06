//! spatie's CipherSweet observer on `User`: every save stores fresh ciphertexts of the same
//! `email` and `public_key` and writes both blind indexes again.

use app::ciphersweet::CipherSweet;
use app::models::User;
use app::testing::portal_country;
use laravel::db;
use laravel::model::update;
use laravel::testing::prelude::*;

const EMAIL: &str = "satoshi@example.org";
const PUBLIC_KEY: &str = "02abcdef";

fn app_url(path: &str) -> String {
    format!("{}/{path}", laravel::config().app.url.trim_end_matches('/'))
}

/// `whereBlind('email', 'email_index', $email)`, which the app itself never asks.
async fn find_by_email(email: &str) -> laravel::Result<Option<i64>> {
    let value = laravel::resolve::<CipherSweet>()
        .await?
        .field("users", "email")
        .blind_index("email_index", email)?;
    let morph_type = User::MORPH_TYPE;

    db::query!(
        "SELECT indexable_id FROM blind_indexes
         WHERE indexable_type = {morph_type} AND name = 'email_index' AND value = {value}"
    )
    .scalar::<i64>()
    .await
}

/// The user's blind indexes as `(name, value)`, by name.
async fn blind_index_values(user: &User) -> laravel::Result<Vec<(String, String)>> {
    let rows = db::table("blind_indexes")
        .filter(db::col("indexable_type").eq(User::MORPH_TYPE) & db::col("indexable_id").eq(user.id))
        .order_by("name");
    let names: Vec<String> = rows.clone().pluck("name").await?;
    let values: Vec<String> = rows.pluck("value").await?;

    Ok(names.into_iter().zip(values).collect())
}

async fn assert_fresh_ciphertexts_of_the_same_plaintext(before: &User) -> laravel::Result<User> {
    let after = User::find_or_fail(before.id).await?;
    assert_ne!(after.email, before.email, "a fresh email ciphertext");
    assert_ne!(after.public_key, before.public_key, "a fresh public key ciphertext");
    assert_eq!(after.email_address().await?.as_deref(), Some(EMAIL));
    assert_eq!(after.public_key_plaintext().await?.as_deref(), Some(PUBLIC_KEY));
    assert_eq!(
        User::find_by_public_key(PUBLIC_KEY).await?.map(|user| user.id),
        Some(before.id)
    );
    assert_eq!(find_by_email(EMAIL).await?, Some(before.id));

    Ok(after)
}

#[laravel::test]
async fn every_save_stores_fresh_ciphertexts_that_still_decrypt_and_match(_app: Application) -> laravel::Result<()> {
    let mut user = User::create_for_login(EMAIL, Some(PUBLIC_KEY), None).await?;
    let before = User::find_or_fail(user.id).await?;

    update!(user {
        timezone: "Europe/Vienna"
    })
    .await?;

    let after = assert_fresh_ciphertexts_of_the_same_plaintext(&before).await?;
    assert_eq!(after.timezone, "Europe/Vienna");
    assert_eq!(user.email, after.email, "the saved model holds what was stored");

    Ok(())
}

/// The parity scenario `settings:livewire-profile-page`: the name, the timezone chooser and the
/// privacy hint's dismiss each save the user, and each save encrypts the row afresh.
#[laravel::test]
async fn the_profile_page_saves_store_fresh_ciphertexts(app: Application) -> laravel::Result<()> {
    portal_country().await?;
    let user = User::create_for_login(EMAIL, Some(PUBLIC_KEY), None).await?;
    let page = app_url("de/settings/profile");

    let before = User::find_or_fail(user.id).await?;
    app.put("/de/settings/profile")
        .acting_as(&before)
        .from(&page)
        .form([("name", "Satoshi")])
        .await
        .assert_redirect_back_without_errors();
    let before = assert_fresh_ciphertexts_of_the_same_plaintext(&before).await?;

    app.put("/de/settings/timezone")
        .acting_as(&before)
        .from(&page)
        .form([("timezone", "America/New_York")])
        .await
        .assert_redirect_back_without_errors();
    let before = assert_fresh_ciphertexts_of_the_same_plaintext(&before).await?;

    app.delete("/meetup-privacy-hint")
        .acting_as(&before)
        .from(&page)
        .await
        .assert_redirect();
    let after = assert_fresh_ciphertexts_of_the_same_plaintext(&before).await?;
    assert!(after.meetup_privacy_hint_dismissed_at.is_some());

    Ok(())
}

#[laravel::test]
async fn a_save_writes_missing_blind_indexes_back(_app: Application) -> laravel::Result<()> {
    let mut user = User::create_for_login(EMAIL, Some(PUBLIC_KEY), None).await?;
    let mut without_keys = User::factory().create().await?;
    let stored = blind_index_values(&user).await?;
    assert_eq!(stored.len(), 2);
    let morph_type = User::MORPH_TYPE;
    db::query!("DELETE FROM blind_indexes WHERE indexable_type = {morph_type}")
        .delete()
        .await?;
    assert_eq!(User::find_by_public_key(PUBLIC_KEY).await?.map(|found| found.id), None);

    update!(user { name: "Satoshi" }).await?;
    update!(without_keys { name: "Hal" }).await?;

    assert_eq!(blind_index_values(&user).await?, stored);
    assert_eq!(
        User::find_by_public_key(PUBLIC_KEY).await?.map(|found| found.id),
        Some(user.id)
    );
    assert_eq!(find_by_email(EMAIL).await?, Some(user.id));
    // spatie indexes a `NULL` field as `""`, as the first login does for a missing key.
    let ciphersweet = laravel::resolve::<CipherSweet>().await?;
    assert_eq!(
        blind_index_values(&without_keys).await?,
        vec![
            (
                "email_index".to_owned(),
                ciphersweet.field("users", "email").blind_index("email_index", "")?
            ),
            (
                "public_key_index".to_owned(),
                ciphersweet
                    .field("users", "public_key")
                    .blind_index("public_key_index", "")?
            ),
        ]
    );
    let saved = User::find_or_fail(without_keys.id).await?;
    assert_eq!((saved.email, saved.public_key), (None, None));

    Ok(())
}

/// Bulk query updates load no models, so they run no hooks: the row keeps its ciphertexts.
#[laravel::test]
async fn a_bulk_update_leaves_the_ciphertexts_alone(_app: Application) -> laravel::Result<()> {
    let user = User::create_for_login(EMAIL, Some(PUBLIC_KEY), None).await?;
    let before = User::find_or_fail(user.id).await?;

    let updated = User::query()
        .filter(User::id.eq(user.id))
        .update()
        .timezone("Europe/Vienna")
        .await?;

    assert_eq!(updated, 1);
    let after = User::find_or_fail(user.id).await?;
    assert_eq!(after.timezone, "Europe/Vienna");
    assert_eq!((&after.email, &after.public_key), (&before.email, &before.public_key));
    assert_eq!(after.email_address().await?.as_deref(), Some(EMAIL));

    Ok(())
}

/// The session guard cycles the remember token with a query, not a model save, so a logout keeps
/// the ciphertexts. The PHP app saves the user there and re-encrypts: the accepted parity entries
/// of `auth:logout` and `auth:mobile-signed-in` stand for exactly this.
#[laravel::test]
async fn a_logout_keeps_the_ciphertexts(app: Application) -> laravel::Result<()> {
    let user = User::create_for_login(EMAIL, Some(PUBLIC_KEY), None).await?;
    let before = User::find_or_fail(user.id).await?;

    app.post("/logout").acting_as(&before).await.assert_guest();

    let after = User::find_or_fail(user.id).await?;
    assert_ne!(after.remember_token, before.remember_token);
    assert_eq!((&after.email, &after.public_key), (&before.email, &before.public_key));

    Ok(())
}
