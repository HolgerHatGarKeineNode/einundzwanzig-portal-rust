use app::models::{ApiChange, Country, Course, Lecturer, Media, User};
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

#[laravel::test]
async fn the_create_form_adds_a_course_and_moves_on_to_its_edit_page(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Country::factory() { code: "de" }).await?;
    let lecturer = create!(Lecturer::factory() { name: "Andreas" }).await?;

    app.get("/de/course-create").await.assert_redirect();
    app.get("/de/course-create")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Courses/Form")
        .equals("lecturers.0.name", "Andreas");

    inertia(
        app.post("/de/courses"),
        json!({ "name": "", "lecturer_id": null, "description": null, "logo": null }),
    )
    .acting_as(&user)
    .await
    .assert_redirect()
    .assert_invalid(&["name", "lecturer_id"]);
    inertia(
        app.post("/de/courses"),
        json!({ "name": "Mastering Bitcoin", "lecturer_id": lecturer.id.to_string(), "description": null, "logo": null }),
    )
    .acting_as(&user)
    .await
    .assert_session_has("status", "Kurs erfolgreich erstellt!");
    let course = Course::query().first().await?.unwrap();
    assert_eq!(course.created_by, Some(user.id));
    assert_eq!(course.lecturer_id, lecturer.id);
    assert_eq!(
        ApiChange::query()
            .filter(ApiChange::resource.eq("course"))
            .count()
            .await?,
        1
    );

    Ok(())
}

#[laravel::test]
async fn only_the_creator_edits_a_course(app: Application) -> laravel::Result<()> {
    let creator = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    create!(Country::factory() { code: "de" }).await?;
    let course = create!(Course::factory() { created_by: creator.id, name: "Lightning" }).await?;
    let edit = format!("/de/course-edit/{}", course.id);
    let save = format!("/de/courses/{}", course.id);
    let body = json!({ "name": "Lightning", "lecturer_id": course.lecturer_id.to_string(), "description": "Kanäle" });

    app.get(&edit).acting_as(&stranger).await.assert_forbidden();
    app.get(&edit)
        .acting_as(&creator)
        .await
        .assert_inertia()
        .component("Courses/Form")
        .equals("form.name", "Lightning")
        .equals("course.logo", Value::Null);
    inertia(app.put(&save), body.clone())
        .acting_as(&stranger)
        .await
        .assert_forbidden();
    inertia(app.put(&save), body)
        .acting_as(&creator)
        .await
        .assert_redirect_to(app_url(edit.trim_start_matches('/')))
        .assert_session_has("status", "Kurs erfolgreich aktualisiert!");
    assert_eq!(
        Course::find(course.id).await?.unwrap().description.as_deref(),
        Some("Kanäle")
    );

    Ok(())
}

/// An edit with a new logo is a multipart `PUT`, as Inertia sends it; without a file it is JSON.
#[laravel::test]
async fn an_edit_saves_with_and_without_a_new_logo(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let _queue = queue::fake();
    let creator = User::factory().create().await?;
    create!(Country::factory() { code: "de" }).await?;
    let course = create!(Course::factory() { created_by: creator.id, name: "Lightning" }).await?;
    let edit = app_url(&format!("de/course-edit/{}", course.id));
    let path = format!("/de/courses/{}", course.id);
    let body = json!({ "name": "Lightning", "lecturer_id": course.lecturer_id.to_string(), "description": "Kanäle" });

    inertia(app.put(&path), body.clone())
        .acting_as(&creator)
        .await
        .assert_redirect_to(&edit)
        .assert_valid(&[]);
    let mut body = body;
    body["description"] = json!("Mit Logo");
    app.put(&path)
        .acting_as(&creator)
        .header("x-inertia", "true")
        .form(multipart(&body))
        .attach("logo", Attachment::fake_image("logo.png", 64, 64))
        .await
        .assert_redirect_to(&edit)
        .assert_valid(&[]);

    assert_eq!(
        Course::find(course.id).await?.unwrap().description.as_deref(),
        Some("Mit Logo")
    );
    let logos = Media::query()
        .filter(Media::model_id.eq(course.id) & Media::collection_name.eq("logo"))
        .count()
        .await?;
    assert_eq!(logos, 1);

    Ok(())
}
