use std::collections::BTreeMap;

use app::models::{Tag, User};
use laravel::db::Json;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

fn names(pairs: &[(&str, &str)]) -> Json<BTreeMap<String, String>> {
    Json(
        pairs
            .iter()
            .map(|(locale, name)| ((*locale).to_owned(), (*name).to_owned()))
            .collect(),
    )
}

#[laravel::test]
async fn guests_cannot_create_tags(app: Application) -> laravel::Result<()> {
    app.post("/tags")
        .header("accept", "application/json")
        .json(json!({ "name": "Lightning", "type": "meetup_event" }))
        .await
        .assert_unauthorized();
    assert_eq!(Tag::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_typed_tag_is_created_in_the_current_locale_only(app: Application) -> laravel::Result<()> {
    create!(Tag::factory() { kind: "meetup_event", order_column: 7 }).await?;
    let user = User::factory().create().await?;

    let response = app
        .post("/tags")
        .acting_as(&user)
        .json(json!({ "name": "  Bitcoin   für  Familien ", "type": "meetup_event" }))
        .await;
    response.assert_ok();

    let tag = Tag::query()
        .filter(Tag::created_by.eq(Some(user.id)))
        .first()
        .await?
        .expect("created");
    assert_eq!(
        tag.name.0,
        BTreeMap::from([("de".to_owned(), "Bitcoin für Familien".to_owned())])
    );
    assert_eq!(tag.slug.0.get("de").map(String::as_str), Some("bitcoin-fur-familien"));
    assert_eq!(tag.source_locale.as_deref(), Some("de"));
    assert_eq!(tag.order_column, Some(8));
    assert!(tag.approved_at.is_some());
    assert!(!tag.featured);
    response.assert_json(json!({
        "id": tag.id,
        "name": "Bitcoin für Familien",
        "featured": false,
        "pending": false,
        "substitutedLocale": null,
        "aliases": ["Bitcoin für Familien", "bitcoin-fur-familien"],
    }));

    Ok(())
}

#[laravel::test]
async fn a_name_in_any_locale_selects_the_existing_tag(app: Application) -> laravel::Result<()> {
    let existing = create!(Tag::factory() {
        kind: "meetup_event",
        name: names(&[("de", "Grundlagen"), ("en", "Basics")]),
    })
    .await?;
    let user = User::factory().create().await?;

    app.post("/tags")
        .acting_as(&user)
        .json(json!({ "name": "basics", "type": "meetup_event" }))
        .await
        .assert_ok()
        .assert_json_path("id", existing.id);
    app.post("/tags")
        .acting_as(&user)
        .json(json!({ "name": "x", "type": "meetup_event" }))
        .await
        .assert_ok()
        .assert_json(Value::Null);
    app.post("/tags")
        .acting_as(&user)
        .json(json!({ "name": "Lightning", "type": "nope" }))
        .await
        .assert_invalid(&["type"]);

    assert_eq!(Tag::query().count().await?, 1);

    Ok(())
}
