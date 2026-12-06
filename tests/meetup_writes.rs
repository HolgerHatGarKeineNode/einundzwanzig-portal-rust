use app::models::{ApiChange, City, Media, Meetup, PersonalAccessToken, User};
use bech32::{Bech32, Hrp};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::{queue, storage};

async fn token(user: &User) -> laravel::Result<String> {
    let secret = laravel::str::uuid().to_string();
    let token = create!(PersonalAccessToken::factory() {
        tokenable: user,
        token: PersonalAccessToken::hash(&secret),
    })
    .await?;

    Ok(format!("{}|{secret}", token.id))
}

/// A key for the encrypted columns of the account an unknown npub gets.
fn app_with_ciphersweet() -> Application {
    app::testing::configure()
        .with_env(
            "CIPHERSWEET_KEY",
            "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
        )
        .create()
}

fn npub(byte: char) -> String {
    let hex_key = byte.to_string().repeat(64);
    bech32::encode::<Bech32>(Hrp::parse("npub").unwrap(), &hex::decode(hex_key).unwrap()).unwrap()
}

/// A meetup created by `creator`, who leads it as the PHP `created` hook made them.
async fn created_by(creator: &User) -> laravel::Result<Meetup> {
    let meetup = create!(Meetup::factory() { created_by: creator.id }).await?;
    meetup.add_creator_as_leader().await?;
    Ok(meetup)
}

#[laravel::test]
async fn a_signed_in_user_creates_a_meetup_and_leads_it(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let city = City::factory().create().await?;

    app.post("/api/meetup")
        .json(json!({ "name": "Einundzwanzig Ansbach", "city_id": city.id }))
        .await
        .assert_unauthorized();

    let response = app
        .post("/api/meetup")
        .token(token(&user).await?)
        .json(json!({ "name": "  Einundzwanzig   Ansbach ", "city_id": city.id }))
        .await;
    response.assert_created();
    assert_eq!(response.json()["data"]["name"], "Einundzwanzig Ansbach");
    assert_eq!(response.json()["data"]["slug"], "einundzwanzig-ansbach");

    let meetup = Meetup::query().first().await?.unwrap();
    assert_eq!(meetup.created_by, Some(user.id));
    assert!(meetup.is_leader(&user).await?);
    let change = ApiChange::query()
        .filter(ApiChange::resource.eq("meetup"))
        .first()
        .await?
        .unwrap();
    assert_eq!(change.user_id, Some(user.id));
    assert_eq!(change.payload["data"]["name"], "Einundzwanzig Ansbach");

    app.post("/api/meetup")
        .token(token(&user).await?)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["name", "city_id"]);

    Ok(())
}

#[laravel::test]
async fn only_the_creator_and_leaders_update_a_meetup(app: Application) -> laravel::Result<()> {
    let creator = User::factory().create().await?;
    let meetup = created_by(&creator).await?;
    let member = User::factory().create().await?;
    meetup.add_member(&member).await?;
    let leader = User::factory().create().await?;
    meetup.promote_leader(leader.id).await?;
    let path = format!("/api/meetup/{}", meetup.id);

    for outsider in [User::factory().create().await?, member] {
        app.patch(&path)
            .token(token(&outsider).await?)
            .json(json!({ "name": "Plan B Lugano" }))
            .await
            .assert_forbidden();
    }

    app.patch(&path)
        .token(token(&leader).await?)
        .json(json!({ "name": "Plan B Lugano" }))
        .await
        .assert_ok()
        .assert_json_path("data.name", "Plan B Lugano");
    // The slug stays what it was, as HasSlug never regenerates it.
    assert_eq!(Meetup::find(meetup.id).await?.unwrap().slug, meetup.slug);
    assert_eq!(
        ApiChange::query()
            .filter(ApiChange::resource.eq("meetup"))
            .count()
            .await?,
        1
    );

    app.patch("/api/meetup/999999")
        .token(token(&leader).await?)
        .json(json!({ "name": "x" }))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_new_logo_replaces_the_old_one(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let queue = queue::fake();
    let creator = User::factory().create().await?;
    let meetup = created_by(&creator).await?;
    let path = format!("/api/meetup/{}/logo", meetup.id);

    app.post(&path)
        .token(token(&User::factory().create().await?).await?)
        .attach("file", Attachment::fake_image("logo.png", 64, 64))
        .await
        .assert_forbidden();
    app.post(&path)
        .token(token(&creator).await?)
        .attach("file", Attachment::fake("logo.pdf", 10))
        .await
        .assert_unprocessable()
        .assert_invalid(&["file"]);

    for _ in 0..2 {
        app.post(&path)
            .token(token(&creator).await?)
            .attach("file", Attachment::fake_image("logo.png", 64, 64))
            .await
            .assert_ok();
    }

    let logos = Media::query()
        .filter(Media::model_id.eq(meetup.id) & Media::collection_name.eq("logo"))
        .get()
        .await?;
    assert_eq!(logos.len(), 1);
    assert_eq!(logos[0].order_column, Some(2));
    assert_eq!(logos[0].generated_conversions, json!({ "preview": true }));
    queue.assert_pushed_times::<app::media::PerformConversions>(2);
    assert!(
        storage::disk("public")?
            .exists(&format!(
                "{}/conversions/{}-preview.jpg",
                logos[0].id, logos[0].file_name
            ))
            .await?
    );

    Ok(())
}

#[laravel::test]
async fn my_meetups_are_joined_and_left_by_slug(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;
    let meetup = Meetup::factory().create().await?;
    meetup.add_member(&other).await?;
    let path = format!("/api/my-meetups/{}", meetup.slug);

    app.post(&path).await.assert_unauthorized();
    app.get(format!("/api/my-meetups/{}", meetup.id))
        .token(token(&user).await?)
        .await
        .assert_forbidden();

    app.post(&path)
        .token(token(&user).await?)
        .await
        .assert_created()
        .assert_json_path("data.id", meetup.id);
    app.post(&path).token(token(&user).await?).await.assert_ok();
    app.get("/api/my-meetups")
        .token(token(&user).await?)
        .await
        .assert_ok()
        .assert_json_path("data.0.id", meetup.id)
        .assert_json_path("data.0.is_leader", false);

    app.delete(&path)
        .token(token(&user).await?)
        .await
        .assert_ok()
        .assert_json_path("data.id", meetup.id);
    assert!(!meetup.has_member(&user).await?);
    assert!(meetup.has_member(&other).await?);
    app.delete(&path).token(token(&user).await?).await.assert_ok();
    app.post("/api/my-meetups/does-not-exist-9999")
        .token(token(&user).await?)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test(app = app_with_ciphersweet)]
async fn leaders_appoint_by_npub_and_never_demote_the_creator(app: Application) -> laravel::Result<()> {
    let creator = User::factory().create().await?;
    let meetup = created_by(&creator).await?;
    let path = format!("/api/meetup/{}/leaders", meetup.id);

    app.post(&path)
        .token(token(&creator).await?)
        .json(json!({ "npub": "not-an-npub" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["npub"]);

    let member = User::factory().create().await?;
    meetup.add_member(&member).await?;
    app.post(&path)
        .token(token(&member).await?)
        .json(json!({ "npub": npub('a') }))
        .await
        .assert_forbidden();

    app.post(&path)
        .token(token(&creator).await?)
        .json(json!({ "npub": npub('a') }))
        .await
        .assert_created();
    let delegate = User::query().filter(User::nostr.eq(npub('a'))).first().await?.unwrap();
    assert!(meetup.is_leader(&delegate).await?);

    app.delete(format!("{path}/{}", creator.id))
        .token(token(&delegate).await?)
        .await
        .assert_forbidden();
    assert!(meetup.is_leader(&creator).await?);

    app.delete(format!("{path}/{}", delegate.id))
        .token(token(&creator).await?)
        .await
        .assert_ok();
    assert!(!meetup.is_leader(&delegate).await?);
    assert!(meetup.has_member(&delegate).await?);

    Ok(())
}

/// P8 repair: the leader list printed each account's `name`, an e-mail address included.
#[laravel::test]
async fn the_leader_list_never_carries_an_email_address(app: Application) -> laravel::Result<()> {
    let creator = create!(User::factory() { name: "creator@example.com", nostr: npub('c') }).await?;
    let meetup = created_by(&creator).await?;

    let response = app
        .get(format!("/api/meetup/{}/leaders", meetup.id))
        .token(token(&creator).await?)
        .await;
    response.assert_ok();
    let shown = response.json()["data"][0]["name"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(shown.starts_with("npub1") && shown.contains('…'), "{shown}");

    Ok(())
}

#[laravel::test]
async fn a_meetup_or_leader_key_that_is_no_number_is_not_found(app: Application) -> laravel::Result<()> {
    let creator = User::factory().create().await?;
    let meetup = created_by(&creator).await?;

    // The PHP app let Postgres reject these keys with a 500 (P8 repair).
    app.patch("/api/meetup/abc")
        .token(token(&creator).await?)
        .json(json!({}))
        .await
        .assert_not_found()
        .assert_exact_json(json!({ "message": "No query results for model [App\\Models\\Meetup] abc" }));
    app.get("/api/my-meetups/abc")
        .token(token(&creator).await?)
        .await
        .assert_not_found();
    app.delete(format!("/api/meetup/{}/leaders/abc", meetup.id))
        .token(token(&creator).await?)
        .await
        .assert_not_found()
        .assert_exact_json(json!({ "message": "No query results for model [App\\Models\\User] abc" }));

    Ok(())
}
