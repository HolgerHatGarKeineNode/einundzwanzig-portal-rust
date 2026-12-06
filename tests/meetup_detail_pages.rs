use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use app::models::{City, Country, Media, Meetup, MeetupEvent, User};
use laravel::db;
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};

mod page_shape;

async fn franken(attendees_public: bool) -> laravel::Result<Meetup> {
    let germany = create!(Country::factory() { name: "Deutschland", code: "de" }).await?;
    let nuremberg =
        create!(City::factory() { country: &germany, name: "Nürnberg", latitude: 49.45, longitude: 11.08 }).await?;

    create!(Meetup::factory() {
        city: &nuremberg,
        name: "Franken",
        slug: "franken",
        intro: "Jeden **Donnerstag**\nim <b>Hinterzimmer</b>, offen für alle Neugierigen hier",
        community: "einundzwanzig",
        telegram_link: "https://t.me/franken",
        attendees_public,
        rsvp_enabled: true,
        nostr_coordinate: format!("31924:{}:franken", "ab".repeat(32)),
    })
    .await
}

#[laravel::test(app = page_shape::app)]
async fn the_landing_page_lists_the_upcoming_dates_and_matches_the_contract(app: Application) -> laravel::Result<()> {
    let meetup = franken(true).await?;
    let logo = create!(Media::factory() {
        model: &meetup,
        file_name: "logo.png",
        generated_conversions: json!({ "thumb": true }),
    })
    .await?;
    let later = create!(MeetupEvent::factory() { meetup: &meetup, start: laravel::now().plus(9.days()) }).await?;
    let next = create!(MeetupEvent::factory() {
        meetup: &meetup,
        start: laravel::now().plus(2.days()),
        description: "Offener Abend",
        osm_name: "Zur Post",
        attendees: json!(["id_1|Anna", "anon_x|Bob"]),
        might_attendees: json!(["anon_y|Cleo"]),
    })
    .await?;
    create!(MeetupEvent::factory() { meetup: &meetup, start: laravel::now().minus(1.day()) }).await?;

    let page = app.get("/de/meetup/franken").await.assert_ok().assert_inertia();

    page.component("Meetups/Landingpage")
        .equals("meetup.id", meetup.id)
        .equals("meetup.logo", format!("http://portal.test/storage/{}/conversions/logo-thumb.jpg", logo.id))
        .equals("meetup.city", "Nürnberg")
        .equals("meetup.country", "Deutschland")
        .equals("meetup.latitude", 49.45)
        .equals("meetup.community", "einundzwanzig")
        .equals("meetup.telegram_link", "https://t.me/franken")
        .equals(
            "meetup.intro_html",
            "<p>Jeden <strong>Donnerstag</strong><br />\nim &lt;b&gt;Hinterzimmer&lt;/b&gt;, offen für alle Neugierigen hier</p>\n",
        )
        .equals("meetup.nostrAddress.state", "published")
        .equals("meetup.nostrAddress.kind", 31924)
        .has_count("events", 2)
        .equals("events.0.id", next.id)
        .equals("events.1.id", later.id)
        .equals("events.0.url", format!("http://portal.test/de/meetup/franken/event/{}", next.id))
        .equals("events.0.description", "Offener Abend")
        .equals("events.0.osm_name", "Zur Post")
        .equals("events.0.attendees", 2)
        .equals("events.0.might_attendees", 1)
        .equals("events.0.edit_url", Value::Null)
        .equals("events.0.delete_url", Value::Null)
        .equals("leadByMe", false)
        .equals("editUrl", Value::Null)
        .equals("createEventUrl", Value::Null)
        .equals("calendar.baseUrl", format!("http://portal.test/stream-calendar?meetup={}", meetup.id))
        .equals("seo.title", "Franken")
        .equals("seo.description", "Jeden **Donnerstag**\nim <b>Hinterzimmer</b>, offen...")
        .equals("seo.image", format!("http://portal.test/storage/{}/logo.png", logo.id))
        .equals("seo.canonical", "http://portal.test/de/meetup/franken");
    page_shape::assert_matches_fixture(&page, "Meetups.Landingpage");

    app.get("/de/meetup/nope").await.assert_not_found();

    Ok(())
}

#[laravel::test(app = page_shape::app)]
async fn a_private_list_hides_the_counts_and_a_leader_gets_the_actions(app: Application) -> laravel::Result<()> {
    let meetup = franken(false).await?;
    let event = create!(MeetupEvent::factory() { meetup: &meetup, start: laravel::now().plus(2.days()), attendees: json!(["anon_a|A"]) }).await?;
    let leader = User::factory().create().await?;
    meetup.leaders().attach(&leader).await?;
    create!(Country::factory() { code: "at" }).await?;

    app.get("/at/meetup/franken")
        .await
        .assert_inertia()
        .equals("events.0.attendees", Value::Null)
        .equals(
            "events.0.url",
            format!("http://portal.test/at/meetup/franken/event/{}", event.id),
        );
    let page = app.get("/de/meetup/franken").acting_as(&leader).await.assert_inertia();
    page.equals("events.0.attendees", 1)
        .equals(
            "events.0.edit_url",
            format!("http://portal.test/de/meetup/{}/events/{}/edit", meetup.id, event.id),
        )
        .equals("leadByMe", true)
        .equals("editUrl", format!("http://portal.test/de/meetup-edit/{}", meetup.id))
        .equals(
            "createEventUrl",
            format!("http://portal.test/de/meetup/{}/events/create", meetup.id),
        );
    page_shape::assert_matches_fixture(&page, "Meetups.Landingpage");
    app.get(format!("/de/meetup/franken/event/{}", event.id))
        .acting_as(&leader)
        .await
        .assert_inertia()
        .equals("canSeeAttendees", true)
        .has_count("attendees", 1);

    Ok(())
}

#[laravel::test(app = page_shape::app)]
async fn the_event_page_shows_the_answers_and_ignores_the_slug(app: Application) -> laravel::Result<()> {
    let meetup = franken(true).await?;
    let anna = User::factory().create().await?;
    let event = create!(MeetupEvent::factory() {
        meetup: &meetup,
        start: laravel::now().plus(2.days()),
        description: "Offener Abend",
        link: "https://franken.example/termin",
        osm_lat: "49.4521".parse::<Decimal>().unwrap(),
        osm_lon: "11.0767".parse::<Decimal>().unwrap(),
        nostr_coordinate: format!("31923:{}:termin-1", "0f".repeat(32)),
        attendees: json!([format!("id_{}|Anna A.", anna.id), "anon_x|Bob"]),
        might_attendees: json!(["id_999999|Gelöscht"]),
    })
    .await?;

    let page = app
        .get(format!("/de/meetup/irgendwas/event/{}", event.id))
        .await
        .assert_ok()
        .assert_inertia();

    page.component("Meetups/Event")
        .equals("meetup.url", "http://portal.test/de/meetup/franken")
        .equals("meetup.city", "Nürnberg")
        .equals("event.id", event.id)
        .equals("event.link", "https://franken.example/termin")
        .equals("event.osm_lat", 49.4521)
        .equals("event.nostrAddress.kind", 31923)
        .equals("rsvpEnabled", true)
        .equals("attendeesPublic", true)
        .equals("canSeeAttendees", true)
        .equals("willShowUp", false)
        .equals("name", "")
        .has_count("attendees", 2)
        .equals("attendees.0.id", anna.id)
        .equals("attendees.0.user.id", anna.id)
        .equals("attendees.0.name", "Anna A.")
        .equals("attendees.1", json!({ "id": -1, "user": null, "name": "Bob" }))
        .equals(
            "mightAttendees.0",
            json!({ "id": 999999, "user": null, "name": "Gelöscht" }),
        )
        .equals(
            "rsvpUrl",
            format!("http://portal.test/de/meetup/franken/event/{}/rsvp", event.id),
        )
        .equals("seo.title", "Franken");
    page_shape::assert_matches_fixture(&page, "Meetups.Event");

    app.get(format!("/de/meetup/meetup-events/l/{}", event.id))
        .await
        .assert_inertia()
        .component("Meetups/Event")
        .equals("event.id", event.id);
    app.get("/de/meetup/franken/event/99999999").await.assert_not_found();
    app.get("/de/meetup/franken/event/abc").await.assert_not_found();
    app.get("/de/meetup/meetup-events/l/abc").await.assert_not_found();
    // The framework's `ModelNotFound` (owner decision B1 WP3).
    app.get("/de/meetup/no-such-meetup")
        .header("accept", "application/json")
        .await
        .assert_not_found()
        .assert_exact_json(json!({ "message": "No query results for model `Meetup` with the key `no-such-meetup`." }));

    Ok(())
}

/// P8 repair: the PHP page printed each answer's name and the account's `name`, either of which can be
/// an e-mail address or a key.
#[laravel::test(app = page_shape::app)]
async fn the_event_page_never_shows_an_attendees_email_address(app: Application) -> laravel::Result<()> {
    const NPUB: &str = "npub1sg6plzptd64u62a878hep2kev88swjh3tw00gjsfl8f237lmu63q0uf63m";
    let meetup = franken(true).await?;
    let mailed = create!(User::factory() { name: "anna@example.com" }).await?;
    let event = create!(MeetupEvent::factory() {
        meetup: &meetup,
        start: laravel::now().plus(2.days()),
        attendees: json!([format!("id_{}|anna@example.com", mailed.id), format!("anon_x|{NPUB}")]),
        might_attendees: json!(["anon_y|gast@example.com"]),
    })
    .await?;
    let path = format!("/de/meetup/franken/event/{}", event.id);

    let page = app.get(&path).await.assert_inertia();
    page.equals("attendees.0.name", "Anonym")
        .equals("attendees.0.user.name", "Anonym")
        .equals("attendees.1.name", "npub1sg6p…f63m")
        .equals("mightAttendees.0.name", "Anonym");
    assert!(!app.get(&path).await.text().contains("@example.com"));
    app.get(format!("/de/meetup/franken/event/{}", event.id))
        .acting_as(&create!(User::factory() { name: "neu@example.com" }).await?)
        .await
        .assert_inertia()
        .equals("name", "");

    Ok(())
}

#[laravel::test(app = page_shape::app)]
async fn the_event_page_prefills_the_viewers_own_answer(app: Application) -> laravel::Result<()> {
    let meetup = franken(false).await?;
    let viewer = User::factory().create().await?;
    let other = create!(User::factory() { id: viewer.id * 10 + 2 }).await?;
    let event = create!(MeetupEvent::factory() {
        meetup: &meetup,
        start: laravel::now().plus(2.days()),
        attendees: json!([format!("id_{}|Jemand", other.id)]),
        might_attendees: json!([format!("id_{}|Spitzname", viewer.id)]),
    })
    .await?;
    let path = format!("/de/meetup/franken/event/{}", event.id);

    app.get(&path)
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .equals("canSeeAttendees", false)
        .equals("attendees", json!([]))
        .equals("mightAttendees", json!([]))
        .equals("willShowUp", false)
        .equals("perhapsShowUp", true)
        .equals("name", "Spitzname");
    app.get(&path)
        .acting_as(&other)
        .await
        .assert_inertia()
        .equals("willShowUp", true)
        .equals("name", "Jemand");

    Ok(())
}

#[laravel::test(app = page_shape::app)]
async fn the_event_page_reads_its_attendees_in_one_query(app: Application) -> laravel::Result<()> {
    let meetup = franken(true).await?;
    let queries = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&queries);
    db::listen(move |_| {
        counter.fetch_add(1, Ordering::Relaxed);
    });

    let mut counts = Vec::new();
    for size in [1, 4] {
        let mut attendees = Vec::new();
        for n in 0..size {
            let user = User::factory().create().await?;
            attendees.push(format!("id_{}|Person {n}", user.id));
        }
        let event = create!(MeetupEvent::factory() {
            meetup: &meetup,
            start: laravel::now().plus(2.days()),
            attendees: json!(attendees),
        })
        .await?;
        queries.store(0, Ordering::Relaxed);
        app.get(format!("/de/meetup/franken/event/{}", event.id))
            .await
            .assert_inertia()
            .has_count("attendees", size);
        counts.push(queries.load(Ordering::Relaxed));
    }

    assert_eq!(counts[0], counts[1], "queries for 1 and for 4 attendees");
    Ok(())
}

/// `deleteEvent`: only a leader gets the "Entfernen" button, and it removes the date.
#[laravel::test]
async fn only_a_leader_deletes_a_date_from_the_landing_page(app: Application) -> laravel::Result<()> {
    let meetup = franken(true).await?;
    let event = create!(MeetupEvent::factory() { meetup: &meetup }).await?;
    let leader = User::factory().create().await?;
    meetup.leaders().attach(&leader).await?;
    let stranger = User::factory().create().await?;
    let app_url = |path: &str| format!("{}/{path}", laravel::config().app.url.trim_end_matches('/'));
    let delete_url = app_url(&format!("de/meetup/{}/events/{}", meetup.id, event.id));

    app.get("/de/meetup/franken")
        .await
        .assert_inertia()
        .equals("events.0.delete_url", Value::Null);
    app.get("/de/meetup/franken")
        .acting_as(&stranger)
        .await
        .assert_inertia()
        .equals("events.0.delete_url", Value::Null);
    app.get("/de/meetup/franken")
        .acting_as(&leader)
        .await
        .assert_inertia()
        .equals("events.0.delete_url", &delete_url);

    app.delete(&delete_url).acting_as(&stranger).await.assert_forbidden();
    assert!(MeetupEvent::find(event.id).await?.is_some());
    app.delete(&delete_url)
        .acting_as(&leader)
        .await
        .assert_redirect_to(app_url("de/meetup/franken"));
    assert!(MeetupEvent::find(event.id).await?.is_none());

    Ok(())
}

/// Issue #157: the event page heads an event with its own title, else its meetup's name, and the
/// landing page's cards carry the title of a titled date only. `"0"` is no title (`$event->title ?:`).
#[laravel::test]
async fn an_event_goes_by_its_own_title_where_it_has_one(app: Application) -> laravel::Result<()> {
    let meetup = franken(true).await?;
    let titled = create!(MeetupEvent::factory() {
        meetup: &meetup,
        start: laravel::now().plus(7.days()),
        title: Some("Einsteigerabend"),
    })
    .await?;
    let untitled = create!(MeetupEvent::factory() {
        meetup: &meetup,
        start: laravel::now().plus(14.days()),
        title: None::<String>,
    })
    .await?;
    let zero = create!(MeetupEvent::factory() {
        meetup: &meetup,
        start: laravel::now().plus(21.days()),
        title: Some("0"),
    })
    .await?;

    app.get(format!("/de/meetup/franken/event/{}", titled.id))
        .await
        .assert_inertia()
        .equals("event.title", "Einsteigerabend")
        .equals("seo.title", "Einsteigerabend");
    app.get(format!("/de/meetup/franken/event/{}", untitled.id))
        .await
        .assert_inertia()
        .equals("event.title", Value::Null)
        .equals("seo.title", "Franken");
    app.get(format!("/de/meetup/franken/event/{}", zero.id))
        .await
        .assert_inertia()
        .equals("event.title", Value::Null)
        .equals("seo.title", "Franken");
    app.get("/de/meetup/franken")
        .await
        .assert_inertia()
        .equals("events.0.title", "Einsteigerabend")
        .equals("events.1.title", Value::Null)
        .equals("events.2.title", Value::Null);

    Ok(())
}

/// The PHP page's notice that publishing became the default (NostrPublishingNoticeTest): for whoever
/// may edit the meetup, and only while publishing is on.
#[laravel::test(app = page_shape::app)]
async fn the_nostr_publishing_notice_is_for_those_who_may_edit_while_publishing_is_on(
    app: Application,
) -> laravel::Result<()> {
    let creator = User::factory().create().await?;
    let mut meetup = franken(true).await?;
    laravel::model::update!(meetup { created_by: creator.id }).await?;
    let (leader, member) = (User::factory().create().await?, User::factory().create().await?);
    meetup.promote_leader(leader.id).await?;
    meetup.add_member(&member).await?;
    let notice = |page: &laravel::inertia::AssertablePage| page.page().props["nostrPublishingNotice"].clone();

    let page = app.get("/de/meetup/franken").acting_as(&leader).await.assert_inertia();
    assert_eq!(notice(&page), true);
    page.equals("editUrl", format!("http://portal.test/de/meetup-edit/{}", meetup.id));
    let page = app.get("/de/meetup/franken").acting_as(&creator).await.assert_inertia();
    assert_eq!(notice(&page), true);
    let page = app.get("/de/meetup/franken").await.assert_inertia();
    assert_eq!(notice(&page), false);
    // A plain member may not edit, so is not told; the page did render for them.
    let page = app.get("/de/meetup/franken").acting_as(&member).await.assert_inertia();
    assert_eq!(notice(&page), false);
    page.equals("meetup.name", "Franken");

    laravel::model::update!(meetup {
        nostr_publishing_enabled: false
    })
    .await?;
    let page = app.get("/de/meetup/franken").acting_as(&leader).await.assert_inertia();
    assert_eq!(notice(&page), false);
    // The same leader still gets the edit button.
    page.equals("editUrl", format!("http://portal.test/de/meetup-edit/{}", meetup.id));

    Ok(())
}
