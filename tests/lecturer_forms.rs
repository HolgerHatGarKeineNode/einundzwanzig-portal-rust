use app::models::{ApiChange, Country, Lecturer, Media, User};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
use laravel::{queue, storage};
use serde_json::Value;

fn app_url(path: &str) -> String {
    format!("{}/{path}", laravel::config().app.url.trim_end_matches('/'))
}

/// The JSON body an Inertia `useForm` submit sends.
fn inertia(request: TestRequest, body: Value) -> TestRequest {
    request
        .header("x-inertia", "true")
        .header("content-type", "application/json")
        .body(body.to_string())
}

/// The multipart fields Inertia's `objectToFormData` sends once the form carries a file.
fn multipart(body: &Value) -> Vec<(String, String)> {
    body.as_object()
        .unwrap()
        .iter()
        .map(|(key, value)| {
            let value = match value {
                Value::Bool(flag) => if *flag { "1" } else { "0" }.to_owned(),
                Value::Null => String::new(),
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            (key.clone(), value)
        })
        .collect()
}

fn fields(name: &str) -> Value {
    json!({
        "name": name,
        "subtitle": null,
        "intro": null,
        "description": null,
        "active": true,
        "website": null,
        "twitter_username": null,
        "nostr": null,
        "lightning_address": null,
        "lnurl": null,
        "node_id": null,
        "paynym": null,
        "avatar": null,
    })
}

#[laravel::test]
async fn the_create_form_adds_a_lecturer_and_moves_on_to_its_edit_page(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Country::factory() { code: "de" }).await?;

    app.get("/de/lecturer-create").await.assert_redirect();
    app.get("/de/lecturer-create")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Lecturers/Form")
        .equals("form.active", true);

    inertia(app.post("/de/lecturers"), fields("Hal Finney"))
        .acting_as(&user)
        .await
        .assert_session_has("status", "Dozent erfolgreich erstellt!");
    let lecturer = Lecturer::query().first().await?.unwrap();
    assert_eq!(lecturer.created_by, Some(user.id));
    assert_eq!(
        ApiChange::query()
            .filter(ApiChange::resource.eq("lecturer"))
            .count()
            .await?,
        1
    );

    inertia(app.post("/de/lecturers"), fields("Hal Finney"))
        .acting_as(&user)
        .await
        .assert_redirect()
        .assert_invalid(&["name"]);
    assert_eq!(Lecturer::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn only_the_creator_edits_a_lecturer(app: Application) -> laravel::Result<()> {
    let creator = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    create!(Country::factory() { code: "de" }).await?;
    let lecturer = create!(Lecturer::factory() { created_by: creator.id, name: "Nick Szabo" }).await?;
    let edit = format!("/de/lecturer-edit/{}", lecturer.id);
    let save = format!("/de/lecturers/{}", lecturer.id);

    app.get(&edit).acting_as(&stranger).await.assert_forbidden();
    app.get(&edit)
        .acting_as(&creator)
        .await
        .assert_inertia()
        .component("Lecturers/Form")
        .equals("form.name", "Nick Szabo")
        .equals("lecturer.avatar", Value::Null);

    inertia(app.put(&save), fields("Nick Szabo"))
        .acting_as(&stranger)
        .await
        .assert_forbidden();
    let mut body = fields("Nick Szabo");
    body["intro"] = json!("Bit Gold");
    inertia(app.put(&save), body)
        .acting_as(&creator)
        .await
        .assert_redirect_to(app_url(edit.trim_start_matches('/')))
        .assert_session_has("status", "Dozent erfolgreich aktualisiert!");
    assert_eq!(
        Lecturer::find(lecturer.id).await?.unwrap().intro.as_deref(),
        Some("Bit Gold")
    );
    assert_eq!(Media::query().count().await?, 0);

    Ok(())
}

/// An edit with a new avatar is a multipart `PUT`, as Inertia sends it; without a file it is JSON.
#[laravel::test]
async fn an_edit_saves_with_and_without_a_new_avatar(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let _queue = queue::fake();
    let creator = User::factory().create().await?;
    create!(Country::factory() { code: "de" }).await?;
    let lecturer = create!(Lecturer::factory() { created_by: creator.id, name: "Nick Szabo" }).await?;
    let edit = app_url(&format!("de/lecturer-edit/{}", lecturer.id));
    let path = format!("/de/lecturers/{}", lecturer.id);

    inertia(app.put(&path), fields("Nick Szabo"))
        .acting_as(&creator)
        .await
        .assert_redirect_to(&edit)
        .assert_valid(&[]);
    let mut body = fields("Nick Szabo");
    body["intro"] = json!("Bit Gold");
    body.as_object_mut().unwrap().remove("avatar");
    app.put(&path)
        .acting_as(&creator)
        .header("x-inertia", "true")
        .form(multipart(&body))
        .attach("avatar", Attachment::fake_image("avatar.png", 64, 64))
        .await
        .assert_redirect_to(&edit)
        .assert_valid(&[]);

    assert_eq!(
        Lecturer::find(lecturer.id).await?.unwrap().intro.as_deref(),
        Some("Bit Gold")
    );
    let avatars = Media::query()
        .filter(Media::model_id.eq(lecturer.id) & Media::collection_name.eq("avatar"))
        .count()
        .await?;
    assert_eq!(avatars, 1);

    Ok(())
}

/// A URL of exactly `length` characters.
fn url_of_length(length: usize) -> String {
    let prefix = "https://example.com/";
    format!("{prefix}{}", "a".repeat(length - prefix.len()))
}

/// The PHP app's create and edit forms (fd926e8): the website takes the 2048 of its widened column.
#[laravel::test]
async fn both_forms_take_a_website_of_2048_characters(app: Application) -> laravel::Result<()> {
    let creator = User::factory().create().await?;
    create!(Country::factory() { code: "de" }).await?;
    let lecturer = create!(Lecturer::factory() { created_by: creator.id, name: "Nick Szabo" }).await?;
    let save = format!("/de/lecturers/{}", lecturer.id);

    for (request, name) in [
        (app.post("/de/lecturers"), "Hal Finney"),
        (app.put(&save), "Nick Szabo"),
    ] {
        let mut body = fields(name);
        body["website"] = json!(url_of_length(2049));
        inertia(request, body)
            .acting_as(&creator)
            .await
            .assert_invalid(&["website"]);
    }

    let mut body = fields("Hal Finney");
    body["website"] = json!(url_of_length(2048));
    inertia(app.post("/de/lecturers"), body.clone())
        .acting_as(&creator)
        .await
        .assert_session_has("status", "Dozent erfolgreich erstellt!");
    body["name"] = json!("Nick Szabo");
    inertia(app.put(&save), body)
        .acting_as(&creator)
        .await
        .assert_session_has("status", "Dozent erfolgreich aktualisiert!");
    let saved = Lecturer::query().get().await?;
    assert_eq!(saved.len(), 2);
    assert!(
        saved
            .iter()
            .all(|lecturer| lecturer.website.as_deref().map(str::len) == Some(2048))
    );

    Ok(())
}
