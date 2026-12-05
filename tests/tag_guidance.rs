//! Issue #149's guidance in the tag picker: every tag's meaning falls back rather than going
//! blank, a promise to visitors is marked, and two tags of one group get a hint that never
//! blocks the save.

use std::collections::BTreeMap;

use app::models::{City, Country, Course, Meetup, MeetupEvent, Tag, User};
use laravel::db::Json;
use laravel::model::create;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
use serde_json::Value;

fn translations(pairs: &[(&str, &str)]) -> Json<BTreeMap<String, String>> {
    Json(
        pairs
            .iter()
            .map(|(locale, text)| ((*locale).to_owned(), (*text).to_owned()))
            .collect(),
    )
}

/// An event tag as the vocabulary seeds them: German and English, named and described.
async fn event_tag(german: &str, description: Option<(&str, &str)>) -> laravel::Result<Tag> {
    create!(Tag::factory() {
        kind: "meetup_event",
        approved_at: Some(laravel::now()),
        name: translations(&[("de", german), ("en", german)]),
        description: description.map(|(de, en)| translations(&[("de", de), ("en", en)])),
        is_commitment: matches!(german, "Familien" | "Einsteiger"),
    })
    .await
}

async fn talk() -> laravel::Result<Tag> {
    event_tag(
        "Vortrag",
        Some((
            "Eine Präsentation ist fester Teil des Programms.",
            "A talk is the centrepiece of the programme.",
        )),
    )
    .await
}

/// A meetup in `code` led by a fresh user.
async fn led_meetup(code: &str) -> laravel::Result<(User, Meetup)> {
    let country = create!(Country::factory() { code: code }).await?;
    let city = create!(City::factory() { country: &country }).await?;
    let meetup = create!(Meetup::factory() { city: &city, slug: "franken" }).await?;
    let leader = User::factory().create().await?;
    meetup.leaders().attach(&leader).await?;
    Ok((leader, meetup))
}

/// The picker options the meetup event form hands its tag picker, by tag id.
async fn options(app: &Application, leader: &User, meetup: &Meetup, language: &str) -> BTreeMap<i64, Value> {
    let chosen = app
        .get(format!("/change_lang_country/{language}"))
        .acting_as(leader)
        .await;
    let page = app
        .get(format!("/de/meetup/{}/events/create", meetup.id))
        .with_cookies_from(&chosen)
        .acting_as(leader)
        .await
        .assert_inertia();
    page.page().props["tags"]
        .as_array()
        .expect("tags")
        .iter()
        .map(|option| (option["id"].as_i64().expect("id"), option.clone()))
        .collect()
}

fn inertia(request: TestRequest, body: Value) -> TestRequest {
    request
        .header("x-inertia", "true")
        .header("content-type", "application/json")
        .body(body.to_string())
}

fn event_with_tags(tag_ids: &[i64]) -> Value {
    json!({
        "startDate": "2030-07-01",
        "startTime": "19:00",
        "title": null,
        "location": "Café Test",
        "description": "Ein Test-Event mit Spielecke.",
        "links": [{ "url": "https://example.com", "label": null }],
        "tagIds": tag_ids,
        "osmPlace": {},
        "seriesMode": false,
    })
}

#[laravel::test]
async fn a_description_falls_back_through_the_tag_locales(_app: Application) -> laravel::Result<()> {
    let german_only = create!(Tag::factory() {
        description: translations(&[("de", "Eine Präsentation ist fester Teil des Programms.")]),
    })
    .await?;
    assert_eq!(
        german_only.display_description("cs"),
        "Eine Präsentation ist fester Teil des Programms."
    );
    assert_eq!(german_only.display_description_locale("cs"), Some("de"));

    let everywhere = create!(Tag::factory() {
        description: translations(&[("de", "Deutscher Text."), ("en", "English text."), ("cs", "Český text.")]),
    })
    .await?;
    assert_eq!(everywhere.display_description("cs"), "Český text.");
    assert_eq!(everywhere.display_description_locale("cs"), Some("cs"));

    // The app fallback comes before the other tag locales, though `de` sorts first.
    let bilingual = create!(Tag::factory() {
        description: translations(&[("de", "Deutscher Text."), ("en", "English text.")]),
    })
    .await?;
    assert_eq!(bilingual.display_description("cs"), "English text.");
    assert_eq!(bilingual.display_description_locale("cs"), Some("en"));

    let undescribed = create!(Tag::factory() {}).await?;
    assert_eq!(undescribed.display_description_locale("cs"), None);
    assert_eq!(undescribed.display_description("cs"), "");

    Ok(())
}

#[laravel::test]
async fn the_description_resolves_apart_from_the_name(_app: Application) -> laravel::Result<()> {
    let tag = create!(Tag::factory() {
        name: translations(&[("de", "Vortrag"), ("en", "Talk")]),
        description: translations(&[("en", "English text."), ("cs", "Český text.")]),
    })
    .await?;

    assert_eq!(tag.display_name("cs"), "Talk");
    assert_eq!(tag.display_description("cs"), "Český text.");
    assert_eq!(tag.display_description_locale("cs"), Some("cs"));

    Ok(())
}

#[laravel::test]
async fn every_option_carries_its_meaning_in_the_readers_language_or_the_fallback(
    app: Application,
) -> laravel::Result<()> {
    let (leader, meetup) = led_meetup("de").await?;
    let talk = talk().await?;
    let bare = event_tag("Lagerfeuerrunde", None).await?;

    let german = options(&app, &leader, &meetup, "de-DE").await;
    assert_eq!(
        german[&talk.id]["description"],
        "Eine Präsentation ist fester Teil des Programms."
    );
    assert_eq!(german[&talk.id]["descriptionSubstitutedLocale"], Value::Null);
    assert_eq!(german[&bare.id]["description"], "");

    // Czech has no text of its own: the English fallback answers, marked as such.
    let czech = options(&app, &leader, &meetup, "cs-CZ").await;
    assert_eq!(
        czech[&talk.id]["description"],
        "A talk is the centrepiece of the programme."
    );
    assert_eq!(czech[&talk.id]["descriptionSubstitutedLocale"], "en");
    assert_eq!(czech[&bare.id]["descriptionSubstitutedLocale"], Value::Null);

    Ok(())
}

#[laravel::test]
async fn promises_families_and_groups_are_flagged_on_the_options(app: Application) -> laravel::Result<()> {
    let (leader, meetup) = led_meetup("de").await?;
    let talk = talk().await?;
    let meetup_tag = event_tag("Stammtisch", None).await?;
    let beginners = event_tag("Einsteiger", None).await?;
    let advanced = event_tag("Fortgeschrittene", None).await?;
    let families = event_tag("Familien", None).await?;
    let workshop = event_tag("Workshop", None).await?;

    let options = options(&app, &leader, &meetup, "de-DE").await;
    let flags = |tag: &Tag| {
        let option = &options[&tag.id];
        (
            option["commitment"].clone(),
            option["familyHint"].clone(),
            option["groups"].clone(),
        )
    };
    assert_eq!(flags(&talk), (json!(false), json!(false), json!(["format"])));
    assert_eq!(flags(&meetup_tag), (json!(false), json!(false), json!(["format"])));
    assert_eq!(flags(&beginners), (json!(true), json!(false), json!(["niveau"])));
    assert_eq!(flags(&advanced), (json!(false), json!(false), json!(["niveau"])));
    assert_eq!(flags(&families), (json!(true), json!(true), json!([])));
    assert_eq!(flags(&workshop), (json!(false), json!(false), json!([])));

    Ok(())
}

/// The family hint asks what is there for children, which only a promise to families owes.
#[laravel::test]
async fn a_families_tag_without_the_promise_raises_no_family_hint(app: Application) -> laravel::Result<()> {
    let (leader, meetup) = led_meetup("de").await?;
    let families = create!(Tag::factory() {
        kind: "meetup_event",
        approved_at: Some(laravel::now()),
        name: translations(&[("de", "Familien"), ("en", "Families")]),
        is_commitment: false,
    })
    .await?;

    let options = options(&app, &leader, &meetup, "de-DE").await;
    assert_eq!(options[&families.id]["commitment"], false);
    assert_eq!(options[&families.id]["familyHint"], false);

    Ok(())
}

#[laravel::test]
async fn the_course_event_form_offers_the_same_picker(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    create!(Country::factory() { code: "de" }).await?;
    let course = create!(Course::factory() { created_by: owner.id }).await?;
    let families = event_tag("Familien", None).await?;

    let page = app
        .get(format!("/de/course/{}/events/create", course.id))
        .acting_as(&owner)
        .await
        .assert_inertia();
    page.component("Courses/EventForm")
        .equals("tags.0.id", families.id)
        .equals("tags.0.familyHint", true)
        .equals("tags.0.commitment", true)
        .equals("tagPicker.canCreateDirectly", true);

    Ok(())
}

#[laravel::test]
async fn a_hint_never_blocks_the_save(app: Application) -> laravel::Result<()> {
    let (leader, meetup) = led_meetup("de").await?;
    let families = event_tag("Familien", None).await?;
    let talk = talk().await?;
    let meetup_tag = event_tag("Stammtisch", None).await?;

    for picked in [vec![families.id], vec![talk.id, meetup_tag.id]] {
        inertia(
            app.post(format!("/de/meetup/{}/events", meetup.id)),
            event_with_tags(&picked),
        )
        .acting_as(&leader)
        .await
        .assert_valid(&["tagIds"])
        .assert_session_has("status", "Event erfolgreich erstellt!");

        let event = MeetupEvent::query()
            .order_by(MeetupEvent::id.desc())
            .first()
            .await?
            .expect("saved");
        let mut tags: Vec<i64> = event.tags().query().get().await?.iter().map(|tag| tag.id).collect();
        tags.sort_unstable();
        let mut expected = picked.clone();
        expected.sort_unstable();
        assert_eq!(tags, expected);
    }

    Ok(())
}
