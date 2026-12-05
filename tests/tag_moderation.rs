use std::collections::BTreeMap;

use app::models::{Country, Tag, User};
use laravel::db::Json;
use laravel::model::create;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
use serde_json::Value;

/// The first of `einundzwanzig.tag_editors`.
const EDITOR_NPUB: &str = "npub1pt0kw36ue3w2g4haxq3wgm6a2fhtptmzsjlc2j2vphtcgle72qesgpjyc6";

fn app_url(path: &str) -> String {
    format!("{}/{path}", laravel::config().app.url.trim_end_matches('/'))
}

fn inertia(request: TestRequest, body: Value) -> TestRequest {
    request
        .header("x-inertia", "true")
        .header("content-type", "application/json")
        .body(body.to_string())
}

async fn editor() -> laravel::Result<User> {
    create!(Country::factory() { code: "de" }).await?;
    create!(User::factory() { nostr: EDITOR_NPUB }).await
}

fn names(pairs: &[(&str, &str)]) -> Json<BTreeMap<String, String>> {
    Json(
        pairs
            .iter()
            .map(|(locale, name)| ((*locale).to_owned(), (*name).to_owned()))
            .collect(),
    )
}

#[laravel::test]
async fn only_tag_editors_moderate(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let tag = create!(Tag::factory() { approved_at: None }).await?;

    app.get("/de/tags/moderation")
        .acting_as(&User::factory().create().await?)
        .await
        .assert_forbidden();
    app.post(format!("/de/tags/moderation/{}/approval", tag.id))
        .acting_as(&User::factory().create().await?)
        .await
        .assert_forbidden();

    app.get("/de/tags/moderation")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Tags/Moderation")
        .equals("tab", "pending")
        .equals("pending.0.id", tag.id)
        .equals("editLocale", "de")
        .equals("seo.title", "Willkommen");

    Ok(())
}

#[laravel::test]
async fn a_suggestion_is_approved_or_rejected(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let kept = create!(Tag::factory() { approved_at: None }).await?;
    let rejected = create!(Tag::factory() { approved_at: None }).await?;

    app.post(format!("/de/tags/moderation/{}/approval", kept.id))
        .acting_as(&editor)
        .await
        .assert_redirect_to(app_url("de/tags/moderation"))
        .assert_session_has("status", "Tag freigegeben.");
    app.delete(format!("/de/tags/moderation/{}", rejected.id))
        .acting_as(&editor)
        .await
        .assert_session_has("status", "Tag abgelehnt und entfernt.");

    assert!(Tag::find(kept.id).await?.expect("kept").approved_at.is_some());
    assert!(Tag::find(rejected.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn the_editor_saves_names_icon_and_this_locales_description(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let tag = create!(Tag::factory() { name: names(&[("de", "Alt"), ("en", "Old")]) }).await?;
    let path = format!("/de/tags/moderation/{}", tag.id);

    inertia(
        app.put(&path),
        json!({ "icon": "nope", "names": { "de": "", "en": "" }, "description": null }),
    )
    .acting_as(&editor)
    .await
    .assert_invalid(&["icon", "names"]);
    inertia(
        app.put(&path),
        json!({ "icon": "bolt", "names": { "de": "  Neu  Tag ", "en": "" }, "description": "Kurz." }),
    )
    .acting_as(&editor)
    .await
    .assert_session_has("status", "Gespeichert.");

    let tag = Tag::find(tag.id).await?.expect("kept");
    assert_eq!(tag.name.0, BTreeMap::from([("de".to_owned(), "Neu Tag".to_owned())]));
    assert_eq!(tag.icon, "bolt");
    assert_eq!(
        tag.description.map(|json| json.0),
        Some(BTreeMap::from([("de".to_owned(), "Kurz.".to_owned())]))
    );

    Ok(())
}

#[laravel::test]
async fn featuring_and_moving_renumber_the_resting_list(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let approved = || Some(laravel::now());
    let first =
        create!(Tag::factory() { kind: "meetup_event", featured: true, order_column: 1, approved_at: approved() })
            .await?;
    let second =
        create!(Tag::factory() { kind: "meetup_event", featured: true, order_column: 2, approved_at: approved() })
            .await?;
    let third = create!(Tag::factory() {
        kind: "meetup_event",
        order_column: 3,
        approved_at: approved(),
        name: names(&[("de", "Dritter")]),
    })
    .await?;

    inertia(
        app.put(format!("/de/tags/moderation/{}/featured", third.id)),
        json!({ "featured": true }),
    )
    .acting_as(&editor)
    .await
    .assert_session_has("reorder_status", "Dritter ist jetzt empfohlen.");
    inertia(
        app.put(format!("/de/tags/moderation/{}/position", third.id)),
        json!({ "position": 0 }),
    )
    .acting_as(&editor)
    .await
    .assert_session_has("reorder_status", "Dritter steht jetzt an Position 1 von 3.");

    let order = |tag: Tag| tag.order_column;
    assert_eq!(order(Tag::find(third.id).await?.expect("tag")), Some(1));
    assert_eq!(order(Tag::find(first.id).await?.expect("tag")), Some(2));
    assert_eq!(order(Tag::find(second.id).await?.expect("tag")), Some(3));

    Ok(())
}

#[laravel::test]
async fn a_signed_in_user_without_the_editor_role_changes_no_tag(app: Application) -> laravel::Result<()> {
    editor().await?;
    let outsider = User::factory().create().await?;
    let tag = create!(Tag::factory() {
        kind: "meetup_event",
        icon: "bolt",
        order_column: 1,
        approved_at: None,
        name: names(&[("de", "Unberührt")]),
    })
    .await?;
    let path = format!("/de/tags/moderation/{}", tag.id);

    for request in [
        inertia(
            app.put(&path),
            json!({ "icon": "star", "names": { "de": "Fremd" }, "description": null }),
        ),
        app.delete(&path),
        app.post(format!("{path}/approval")),
        inertia(app.put(format!("{path}/featured")), json!({ "featured": true })),
        inertia(app.put(format!("{path}/position")), json!({ "position": 5 })),
    ] {
        request.acting_as(&outsider).await.assert_forbidden();
    }

    let kept = Tag::find(tag.id).await?.expect("the tag survives");
    assert_eq!(kept.name.0, BTreeMap::from([("de".to_owned(), "Unberührt".to_owned())]));
    assert_eq!(kept.icon, "bolt");
    assert!(!kept.featured);
    assert_eq!(kept.order_column, Some(1));
    assert!(kept.approved_at.is_none());

    Ok(())
}

#[laravel::test]
async fn a_guest_is_refused_like_any_non_editor(app: Application) -> laravel::Result<()> {
    editor().await?;
    let tag = create!(Tag::factory() { approved_at: None, name: names(&[("de", "Unberührt")]) }).await?;

    app.get("/de/tags/moderation")
        .await
        .assert_forbidden()
        .assert_header_missing("location")
        .assert_header_contains("content-type", "text/html")
        .assert_inertia()
        .component("Error")
        .equals("error.status", 403);
    // `abort_unless(…, 403)` carries no message, and a JSON client reads exactly that.
    app.get("/de/tags/moderation")
        .header("accept", "application/json")
        .await
        .assert_forbidden()
        .assert_exact_json(json!({ "message": "" }));
    inertia(
        app.put(format!("/de/tags/moderation/{}", tag.id)),
        json!({ "icon": "star", "names": { "de": "Fremd" }, "description": null, "locale": "de" }),
    )
    .await
    .assert_forbidden();
    app.post(format!("/de/tags/moderation/{}/approval", tag.id))
        .await
        .assert_forbidden();
    app.get("/xx/tags/moderation").await.assert_not_found();

    let kept = Tag::find(tag.id).await?.expect("the tag survives");
    assert_eq!(kept.name.0, BTreeMap::from([("de".to_owned(), "Unberührt".to_owned())]));
    assert!(kept.approved_at.is_none());

    Ok(())
}

#[laravel::test]
async fn the_czech_communitys_tag_editor_moderates(app: Application) -> laravel::Result<()> {
    create!(Country::factory() { code: "de" }).await?;
    let ibobik = create!(User::factory() {
        nostr: "npub1axq2gs86umcggn6w4sfft9l07l35kp3nm0gj7y7necx3xhwegehse6hyk6",
    })
    .await?;

    app.get("/de/tags/moderation")
        .acting_as(&ibobik)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Tags/Moderation");

    Ok(())
}

#[laravel::test]
async fn commitment_tags_are_marked_in_every_row(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let families = create!(Tag::factory() {
        kind: "meetup_event",
        is_commitment: true,
        approved_at: Some(laravel::now()),
        name: names(&[("de", "Familien"), ("en", "Families")]),
    })
    .await?;
    let plain = create!(Tag::factory() {
        kind: "meetup_event",
        approved_at: Some(laravel::now()),
        name: names(&[("de", "Vortrag"), ("en", "Talk")]),
    })
    .await?;
    let suggestion = create!(Tag::factory() { is_commitment: true, approved_at: None }).await?;

    let page = app.get("/de/tags/moderation").acting_as(&editor).await.assert_inertia();
    let props = page.page().props.clone();
    let commitment = |rows: &str, id: i64| {
        props[rows]
            .as_array()
            .expect(rows)
            .iter()
            .find(|row| row["id"] == id)
            .map(|row| row["commitment"].clone())
    };
    assert_eq!(commitment("vocabulary", families.id), Some(json!(true)));
    assert_eq!(commitment("vocabulary", plain.id), Some(json!(false)));
    assert_eq!(commitment("pending", suggestion.id), Some(json!(true)));

    Ok(())
}

#[laravel::test]
async fn the_description_switch_offers_every_tag_locale_with_its_first_countrys_flag(
    app: Application,
) -> laravel::Result<()> {
    let editor = editor().await?;
    let flags = [
        ("cs", "cz"),
        ("de", "de"),
        ("en", "gb"),
        ("es", "es"),
        ("hu", "hu"),
        ("lv", "lv"),
        ("nl", "nl"),
        ("pl", "pl"),
        ("pt", "pt"),
    ];

    let page = app.get("/de/tags/moderation").acting_as(&editor).await.assert_inertia();
    let languages = page.page().props["languages"].as_array().expect("languages").clone();
    assert_eq!(languages.len(), flags.len());
    for (language, (code, flag)) in languages.iter().zip(flags) {
        assert_eq!(language["code"], code);
        assert_eq!(
            language["flag"],
            app_url(&format!("vendor/blade-flags/country-{flag}.svg"))
        );
        assert!(!language["name"].as_str().unwrap_or_default().is_empty());
    }

    Ok(())
}

#[laravel::test]
async fn the_editor_saves_into_the_switched_language(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let tag = create!(Tag::factory() {
        kind: "meetup_event",
        approved_at: Some(laravel::now()),
        name: names(&[("de", "Selbstverwahrung")]),
    })
    .await?;
    let save = |locale: Value, description: &str| {
        inertia(
            app.put(format!("/de/tags/moderation/{}", tag.id)),
            json!({
                "icon": "bolt",
                "names": { "de": "Selbstverwahrung" },
                "description": description,
                "locale": locale,
            }),
        )
        .acting_as(&editor)
    };
    let descriptions = async || {
        Tag::find(tag.id)
            .await
            .map(|tag| tag.expect("kept").description.map(|json| json.0).unwrap_or_default())
    };

    save(json!("cs"), "Český text.")
        .await
        .assert_session_has("status", "Gespeichert.");
    assert_eq!(
        descriptions().await?,
        BTreeMap::from([("cs".to_owned(), "Český text.".to_owned())])
    );

    // A language the vocabulary does not carry reaches no JSON key: the request's own takes it.
    save(json!("xx"), "Eingeschmuggelter Text.")
        .await
        .assert_session_has("status", "Gespeichert.");
    assert_eq!(
        descriptions().await?,
        BTreeMap::from([
            ("cs".to_owned(), "Český text.".to_owned()),
            ("de".to_owned(), "Eingeschmuggelter Text.".to_owned()),
        ])
    );

    // The switch reloads the stored text of the chosen language from these props.
    app.get("/de/tags/moderation")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("editLocale", "de")
        .equals("vocabulary.0.descriptions.cs", "Český text.")
        .equals("vocabulary.0.descriptions.de", "Eingeschmuggelter Text.");

    Ok(())
}

#[laravel::test]
async fn a_suggestion_opens_with_its_stored_texts_and_a_save_keeps_the_others(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let tag = create!(Tag::factory() {
        approved_at: None,
        name: names(&[("de", "Vortrag"), ("en", "Talk"), ("cs", "Přednáška")]),
        description: Some(names(&[("de", "Deutscher Text."), ("cs", "Český text.")])),
    })
    .await?;

    // The editor starts from these, as `edit()` filled `editNames` and `editDescription`.
    app.get("/de/tags/moderation")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("pending.0.id", tag.id)
        .equals("pending.0.names.en", "Talk")
        .equals("pending.0.names.cs", "Přednáška")
        .equals("pending.0.descriptions.de", "Deutscher Text.")
        .equals("pending.0.descriptions.cs", "Český text.");

    // One name retyped, the rest sent back as the editor showed them: nothing else is lost.
    inertia(
        app.put(format!("/de/tags/moderation/{}", tag.id)),
        json!({
            "icon": "microphone",
            "names": { "de": "Vortrag", "en": "Talk", "cs": "Přednáška (CZ)" },
            "description": "Deutscher Text.",
            "locale": "de",
        }),
    )
    .acting_as(&editor)
    .await
    .assert_session_has("status", "Gespeichert.");

    let tag = Tag::find(tag.id).await?.expect("kept");
    assert_eq!(
        tag.name.0,
        names(&[("de", "Vortrag"), ("en", "Talk"), ("cs", "Přednáška (CZ)")]).0
    );
    assert_eq!(
        tag.description.map(|json| json.0),
        Some(names(&[("de", "Deutscher Text."), ("cs", "Český text.")]).0)
    );

    Ok(())
}
