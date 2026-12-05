//! Issue #167 (`MeetupSlugChangeTest`): a meetup's URL slug can be changed without breaking links.

use app::models::{City, Country, Meetup, MeetupEvent, MeetupSlugRedirect, PersonalAccessToken, User};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::testing::{TestRequest, TestResponse};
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

struct World {
    city: City,
    creator: User,
    meetup: Meetup,
}

async fn world() -> laravel::Result<World> {
    let country = create!(Country::factory() { code: "de" }).await?;
    let city = create!(City::factory() { country: &country }).await?;
    let creator = User::factory().create().await?;
    let meetup = create!(Meetup::factory() {
        city: &city,
        name: "Testovaci zaznam",
        slug: "testovaci-zaznam-z-nostr",
        community: "einundzwanzig",
        created_by: creator.id,
    })
    .await?;
    meetup.add_creator_as_leader().await?;

    Ok(World { city, creator, meetup })
}

/// `updateMeetup` with the form as it stands and `slug` as typed.
async fn save(app: &Application, world: &World, slug: &str, intro: &str) -> TestResponse {
    let body = json!({
        "name": "Testovaci zaznam",
        "slug": slug,
        "city_id": world.city.id.to_string(),
        "intro": intro,
        "telegram_link": null,
        "webpage": null,
        "twitter_username": null,
        "matrix_group": null,
        "nostr": null,
        "simplex": null,
        "signal": null,
        "community": "einundzwanzig",
        "github_data": null,
        "visible_on_map": true,
        "rsvp_enabled": false,
        "attendees_public": false,
        "nostr_publishing_enabled": false,
    });
    inertia(app.put(format!("/de/meetups/{}", world.meetup.id)), body)
        .acting_as(&world.creator)
        .await
}

/// `updatedSlug()` / `slugFromName()`: the live check of the edit page.
async fn check(app: &Application, world: &World, query: &str) -> TestResponse {
    app.get(format!("/de/meetups/{}/slug?{query}", world.meetup.id))
        .header("accept", "application/json")
        .acting_as(&world.creator)
        .await
}

async fn slug_of(meetup: &Meetup) -> laravel::Result<String> {
    Ok(Meetup::find(meetup.id).await?.unwrap().slug)
}

async fn retired(meetup: &Meetup) -> laravel::Result<Vec<String>> {
    Ok(MeetupSlugRedirect::query()
        .filter(MeetupSlugRedirect::meetup_id.eq(meetup.id))
        .order_by(MeetupSlugRedirect::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|redirect| redirect.slug)
        .collect())
}

#[laravel::test]
async fn a_new_slug_is_saved_and_the_old_one_redirects(app: Application) -> laravel::Result<()> {
    let world = world().await?;

    save(&app, &world, "einundzwanzig-praha", "Stammtisch")
        .await
        .assert_redirect_to(app_url(&format!("de/meetup-edit/{}", world.meetup.id)))
        .assert_session_has(
            "slug_status",
            "Neue Adresse gespeichert. Links auf die alte Adresse /meetup/testovaci-zaznam-z-nostr leiten automatisch hierher weiter.",
        );
    assert_eq!(slug_of(&world.meetup).await?, "einundzwanzig-praha");
    assert_eq!(retired(&world.meetup).await?, ["testovaci-zaznam-z-nostr"]);

    app.get(format!("/de/meetup-edit/{}", world.meetup.id))
        .acting_as(&world.creator)
        .await
        .assert_inertia()
        .equals("form.slug", "einundzwanzig-praha")
        .equals("slug.current", "einundzwanzig-praha")
        .equals("slug.nameSlug", "testovaci-zaznam")
        .equals("slug.base", app_url("de/meetup/"))
        .equals("slug.retired", json!(["testovaci-zaznam-z-nostr"]))
        .equals("slug.check", app_url(&format!("de/meetups/{}/slug", world.meetup.id)));

    Ok(())
}

#[laravel::test]
async fn what_is_typed_is_normalised_and_the_name_gives_a_slug_on_request(app: Application) -> laravel::Result<()> {
    let world = world().await?;

    check(&app, &world, "slug=%20%20Bitcoin%20K%C3%B6ln!%20%20")
        .await
        .assert_ok()
        .assert_json(json!({ "slug": "bitcoin-koeln", "error": null, "name_slug": null }));
    check(&app, &world, "slug=Einundzwanzig%20Brno&name=Einundzwanzig%20Brno")
        .await
        .assert_ok()
        .assert_json(json!({
            "slug": "einundzwanzig-brno",
            "error": null,
            "name_slug": "einundzwanzig-brno",
        }));
    // The meetup's own slug is not checked.
    check(&app, &world, "slug=testovaci-zaznam-z-nostr")
        .await
        .assert_ok()
        .assert_json_path("error", Value::Null);

    // Only who may edit the meetup may ask.
    let stranger = User::factory().create().await?;
    app.get(format!("/de/meetups/{}/slug?slug=x", world.meetup.id))
        .header("accept", "application/json")
        .acting_as(&stranger)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn a_slug_another_meetup_carries_is_refused_while_typing_and_on_save(app: Application) -> laravel::Result<()> {
    let world = world().await?;
    create!(Meetup::factory() { city: &world.city, name: "Einundzwanzig Praha", slug: "einundzwanzig-praha" }).await?;

    check(&app, &world, "slug=einundzwanzig-praha")
        .await
        .assert_ok()
        .assert_json_path("error", "Diese Adresse gehört bereits zum Meetup Einundzwanzig Praha.");
    save(&app, &world, "einundzwanzig-praha", "Stammtisch")
        .await
        .assert_invalid_messages(&[("slug", "Diese Adresse gehört bereits zum Meetup Einundzwanzig Praha.")]);
    assert_eq!(slug_of(&world.meetup).await?, "testovaci-zaznam-z-nostr");

    Ok(())
}

#[laravel::test]
async fn a_slug_that_is_given_up_reserved_or_empty_is_refused(app: Application) -> laravel::Result<()> {
    let world = world().await?;
    let other =
        create!(Meetup::factory() { city: &world.city, name: "Praha neu", slug: "einundzwanzig-praha-neu" }).await?;
    create!(MeetupSlugRedirect {
        meetup_id: other.id,
        slug: "einundzwanzig-praha"
    })
    .await?;

    let refused = [
        (
            "einundzwanzig-praha",
            "Diese Adresse hat früher das Meetup Praha neu verwendet und leitet noch dorthin weiter.",
        ),
        ("meetup-events", "Diese Adresse ist für das Portal reserviert."),
        ("!!!", "Slug muss ausgefüllt werden."),
    ];
    for (slug, message) in refused {
        save(&app, &world, slug, "Stammtisch")
            .await
            .assert_invalid_messages(&[("slug", message)]);
    }
    assert_eq!(slug_of(&world.meetup).await?, "testovaci-zaznam-z-nostr");
    assert!(retired(&world.meetup).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_meetup_takes_back_a_slug_it_gave_up(app: Application) -> laravel::Result<()> {
    let mut world = world().await?;
    update!(world.meetup { slug: "einundzwanzig-praha" }).await?;

    save(&app, &world, "testovaci-zaznam-z-nostr", "Stammtisch")
        .await
        .assert_redirect_to(app_url(&format!("de/meetup-edit/{}", world.meetup.id)));
    assert_eq!(slug_of(&world.meetup).await?, "testovaci-zaznam-z-nostr");
    assert_eq!(retired(&world.meetup).await?, ["einundzwanzig-praha"]);

    Ok(())
}

#[laravel::test]
async fn an_untouched_legacy_slug_is_not_checked(app: Application) -> laravel::Result<()> {
    let mut world = world().await?;
    update!(world.meetup { slug: "Legacy_Slug" }).await?;

    save(&app, &world, "Legacy_Slug", "Neue Einführung")
        .await
        .assert_redirect_to(app_url(&format!("de/meetup-edit/{}", world.meetup.id)))
        .assert_session_missing("slug_status");
    let saved = Meetup::find(world.meetup.id).await?.unwrap();
    assert_eq!(saved.slug, "Legacy_Slug");
    assert_eq!(saved.intro.as_deref(), Some("Neue Einführung"));

    Ok(())
}

/// The redirect is the model's, so it is left behind however the slug changes.
#[laravel::test]
async fn a_retired_slug_is_recorded_and_keeps_its_links_working(app: Application) -> laravel::Result<()> {
    let mut world = world().await?;
    let event = create!(MeetupEvent::factory() { meetup_id: world.meetup.id }).await?;
    update!(world.meetup { slug: "einundzwanzig-praha" }).await?;
    assert_eq!(retired(&world.meetup).await?, ["testovaci-zaznam-z-nostr"]);

    app.get("/de/meetup/testovaci-zaznam-z-nostr?ref=flyer")
        .await
        .assert_status(301)
        .assert_redirect_to(app_url("de/meetup/einundzwanzig-praha?ref=flyer"));
    // The query comes back as `getQueryString()` normalizes it: sorted by name, RFC 3986 encoded.
    app.get("/de/meetup/testovaci-zaznam-z-nostr?ref=flyer&b=2&a=1")
        .await
        .assert_status(301)
        .assert_redirect_to(app_url("de/meetup/einundzwanzig-praha?a=1&b=2&ref=flyer"));
    app.get("/de/meetup/testovaci-zaznam-z-nostr?utm=a+b")
        .await
        .assert_redirect_to(app_url("de/meetup/einundzwanzig-praha?utm=a%20b"));
    // A Latin-1 escape is not UTF-8; OLD sends its bytes back unchanged.
    app.get("/de/meetup/testovaci-zaznam-z-nostr?q=M%FCnchen")
        .await
        .assert_redirect_to(app_url("de/meetup/einundzwanzig-praha?q=M%FCnchen"));
    app.get("/de/meetup/einundzwanzig-praha").await.assert_ok();
    // The event page goes by the event's id; its slug segment is never looked up.
    app.get(format!("/de/meetup/testovaci-zaznam-z-nostr/event/{}", event.id))
        .await
        .assert_ok();
    app.get("/de/meetup/gibt-es-nicht").await.assert_not_found();

    // A POST for a retired slug reaches the meetup directly, as a redirect would turn it into a GET.
    let member = User::factory().create().await?;
    let secret = laravel::str::uuid().to_string();
    let token = create!(PersonalAccessToken::factory() {
        tokenable: &member,
        token: PersonalAccessToken::hash(&secret),
    })
    .await?;
    app.post("/api/my-meetups/testovaci-zaznam-z-nostr")
        .token(format!("{}|{secret}", token.id))
        .await
        .assert_created()
        .assert_json_path("data.id", world.meetup.id);

    Ok(())
}

/// BTC Map keys a community by its id, so the id stays the first slug a meetup ever had.
#[laravel::test]
async fn the_btc_map_community_id_survives_slug_changes(app: Application) -> laravel::Result<()> {
    let mut world = world().await?;
    update!(world.meetup { slug: "einundzwanzig-praha" }).await?;
    update!(world.meetup { slug: "einundzwanzig-praha-2" }).await?;

    let ids: Vec<Value> = app
        .get("/api/btc-map-communities")
        .await
        .assert_ok()
        .json()
        .as_array()
        .unwrap()
        .iter()
        .map(|community| community["id"].clone())
        .collect();
    assert_eq!(ids, [json!("testovaci-zaznam-z-nostr")]);

    Ok(())
}

#[laravel::test]
async fn the_database_refuses_a_duplicate_slug_past_the_form(_app: Application) -> laravel::Result<()> {
    let world = world().await?;

    let duplicate = create!(Meetup::factory() { city: &world.city, slug: "testovaci-zaznam-z-nostr" }).await;
    assert!(duplicate.is_err(), "meetups_slug_unique");

    Ok(())
}
