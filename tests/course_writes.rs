use app::models::{ApiChange, Course, Lecturer, Media, PersonalAccessToken, User};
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

fn app_url(path: &str) -> String {
    format!("{}/{path}", laravel::config().app.url.trim_end_matches('/'))
}

#[laravel::test]
async fn a_signed_in_user_adds_a_course(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let lecturer = Lecturer::factory().create().await?;

    app.post("/api/courses")
        .json(json!({ "name": "Bitcoin 101", "lecturer_id": lecturer.id }))
        .await
        .assert_unauthorized();
    let created = app
        .post("/api/courses")
        .token(token(&user).await?)
        .json(json!({ "name": " Bitcoin   101 ", "lecturer_id": lecturer.id, "description": " Basics \n" }))
        .await;
    created.assert_created();
    assert_eq!(created.json()["data"]["name"], "Bitcoin 101");
    assert_eq!(created.json()["data"]["description"], "Basics");
    assert_eq!(created.json()["data"]["created_by"], user.id);
    assert_eq!(created.json()["data"]["logo"], app_url("img/einundzwanzig.png"));
    let course = Course::query().first().await?.unwrap();

    let change = ApiChange::query().first().await?.unwrap();
    assert_eq!(change.resource, "course");
    assert_eq!(
        change.payload["links"]["self"],
        app_url(&format!("api/courses/{}", course.id))
    );

    let refused = app
        .post("/api/courses")
        .token(token(&user).await?)
        .json(json!({ "name": "", "lecturer_id": 999_999 }))
        .await;
    refused.assert_unprocessable().assert_invalid(&["name", "lecturer_id"]);
    assert_eq!(
        refused.json()["errors"]["lecturer_id"][0],
        "The specified lecturer does not exist."
    );

    Ok(())
}

#[laravel::test]
async fn only_the_creator_changes_a_course(app: Application) -> laravel::Result<()> {
    let creator = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let course = create!(Course::factory() { created_by: creator.id, name: "Lightning" }).await?;
    let path = format!("/api/courses/{}", course.id);

    app.patch(&path)
        .token(token(&stranger).await?)
        .json(json!({ "description": "x" }))
        .await
        .assert_forbidden();
    app.patch(&path)
        .token(token(&creator).await?)
        .json(json!({ "description": "Channels" }))
        .await
        .assert_ok()
        .assert_json_path("data.name", "Lightning")
        .assert_json_path("data.description", "Channels");
    assert_eq!(ApiChange::query().count().await?, 1);
    app.patch(&path)
        .token(token(&creator).await?)
        .json(json!({ "name": null }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["name"]);
    // The PHP app let Postgres reject the key with a 500 (P8 repair).
    app.patch("/api/courses/abc")
        .token(token(&creator).await?)
        .json(json!({}))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_creator_replaces_the_logo(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let queue = queue::fake();
    let creator = User::factory().create().await?;
    let course = create!(Course::factory() { created_by: creator.id }).await?;
    let path = format!("/api/courses/{}/logo", course.id);

    app.post(&path)
        .token(token(&User::factory().create().await?).await?)
        .attach("file", Attachment::fake_image("logo.png", 64, 64))
        .await
        .assert_forbidden();
    for _ in 0..2 {
        app.post(&path)
            .token(token(&creator).await?)
            .attach("file", Attachment::fake_image("logo.png", 64, 64))
            .await
            .assert_ok();
    }

    let logos = Media::query()
        .filter(Media::model_id.eq(course.id) & Media::collection_name.eq("logo"))
        .get()
        .await?;
    assert_eq!(logos.len(), 1);
    assert_eq!(logos[0].model_type.to_string(), "App\\Models\\Course");
    queue.assert_pushed_times::<app::media::PerformConversions>(2);

    Ok(())
}
