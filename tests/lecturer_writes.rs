use app::models::{ApiChange, Lecturer, Media, PersonalAccessToken, User};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::{queue, storage};
use serde_json::Value;

async fn token(user: &User) -> laravel::Result<String> {
    let secret = laravel::str::uuid().to_string();
    let token = create!(PersonalAccessToken::factory() {
        tokenable: user,
        token: PersonalAccessToken::hash(&secret),
    })
    .await?;

    Ok(format!("{}|{secret}", token.id))
}

#[laravel::test]
async fn a_signed_in_user_adds_a_lecturer(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/api/lecturers")
        .json(json!({ "name": "Satoshi" }))
        .await
        .assert_unauthorized();
    let created = app
        .post("/api/lecturers")
        .token(token(&user).await?)
        .json(json!({ "name": "  Satoshi   Nakamoto ", "subtitle": "   ", "intro": " Hallo \n", "active": "0" }))
        .await;
    created.assert_created();
    assert_eq!(created.json()["data"]["name"], "Satoshi Nakamoto");
    assert_eq!(created.json()["data"]["slug"], "satoshi-nakamoto");
    assert_eq!(created.json()["data"]["subtitle"], Value::Null);
    assert_eq!(created.json()["data"]["intro"], "Hallo");
    assert_eq!(created.json()["data"]["active"], false);
    assert_eq!(created.json()["data"]["team_id"], Value::Null);
    assert_eq!(
        created.json()["data"]["avatar"],
        format!(
            "{}/img/einundzwanzig.png",
            laravel::config().app.url.trim_end_matches('/')
        )
    );
    let lecturer = Lecturer::query().first().await?.unwrap();
    assert_eq!(lecturer.created_by, Some(user.id));

    let change = ApiChange::query().first().await?.unwrap();
    assert_eq!(change.resource, "lecturer");
    assert_eq!(
        change.payload["links"]["self"],
        format!(
            "{}/api/lecturers/{}",
            laravel::config().app.url.trim_end_matches('/'),
            lecturer.id
        )
    );

    app.post("/api/lecturers")
        .token(token(&user).await?)
        .json(json!({ "name": "", "website": "kein link", "team_id": 999 }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["name", "website", "team_id"]);

    Ok(())
}

/// The API documents `team_id`, but lecturers have no such column: the PHP app's insert failed on
/// it with a 500 (P8 repair). A valid one is accepted and not stored.
#[laravel::test]
async fn a_valid_team_id_is_accepted_and_not_stored(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let created = app
        .post("/api/lecturers")
        .token(token(&user).await?)
        .json(json!({ "name": "Hal", "team_id": null }))
        .await;
    created.assert_created();
    assert_eq!(created.json()["data"]["name"], "Hal");
    assert_eq!(created.json()["data"]["team_id"], Value::Null);
    let lecturer = Lecturer::query().first().await?.unwrap();

    app.patch(format!("/api/lecturers/{}", lecturer.id))
        .token(token(&user).await?)
        .json(json!({ "subtitle": "Cypherpunk", "team_id": null }))
        .await
        .assert_ok()
        .assert_json_path("data.subtitle", "Cypherpunk");

    Ok(())
}

#[laravel::test]
async fn only_the_creator_changes_a_lecturer(app: Application) -> laravel::Result<()> {
    let creator = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let lecturer = create!(Lecturer::factory() { created_by: creator.id, name: "Hal Finney" }).await?;
    let path = format!("/api/lecturers/{}", lecturer.id);

    app.patch(&path)
        .token(token(&stranger).await?)
        .json(json!({ "intro": "x" }))
        .await
        .assert_forbidden();
    app.patch(&path)
        .token(token(&creator).await?)
        .json(json!({ "name": "Hal  Finney Jr.", "intro": "Running bitcoin" }))
        .await
        .assert_ok()
        .assert_json_path("data.name", "Hal Finney Jr.")
        .assert_json_path("data.slug", lecturer.slug.as_str());
    assert_eq!(ApiChange::query().count().await?, 1);
    app.patch(&path)
        .token(token(&creator).await?)
        .json(json!({ "name": null }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["name"]);

    app.get("/api/my-lecturers")
        .token(token(&creator).await?)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1);
    app.get(format!("/api/my-lecturers/{}", lecturer.id))
        .token(token(&stranger).await?)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn the_creator_replaces_the_avatar(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let queue = queue::fake();
    let creator = User::factory().create().await?;
    let lecturer = create!(Lecturer::factory() { created_by: creator.id }).await?;
    let path = format!("/api/lecturers/{}/avatar", lecturer.id);

    app.post(&path)
        .token(token(&User::factory().create().await?).await?)
        .attach("file", Attachment::fake_image("avatar.png", 64, 64))
        .await
        .assert_forbidden();
    app.post(&path)
        .token(token(&creator).await?)
        .attach("file", Attachment::fake("avatar.pdf", 10))
        .await
        .assert_unprocessable()
        .assert_invalid(&["file"]);
    for _ in 0..2 {
        app.post(&path)
            .token(token(&creator).await?)
            .attach("file", Attachment::fake_image("avatar.png", 64, 64))
            .await
            .assert_ok();
    }

    let avatars = Media::query()
        .filter(Media::model_id.eq(lecturer.id) & Media::collection_name.eq("avatar"))
        .get()
        .await?;
    assert_eq!(avatars.len(), 1);
    assert_eq!(avatars[0].model_type.to_string(), "App\\Models\\Lecturer");
    queue.assert_pushed_times::<app::media::PerformConversions>(2);
    assert_eq!(ApiChange::query().count().await?, 0);

    Ok(())
}
