use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use app::models::{City, Country, Meetup, MeetupEvent, Region, User};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};

mod page_shape;

struct World {
    germany: Country,
    bavaria: Region,
    nuremberg: City,
    berlin: City,
}

async fn world() -> laravel::Result<World> {
    let germany =
        create!(Country::factory() { name: "Deutschland", code: "de", latitude: 51.0, longitude: 10.0 }).await?;
    let bavaria = create!(Region::factory() { country: &germany, code: "by", name: "Bayern" }).await?;
    let nuremberg = create!(City::factory() {
        country: &germany,
        region_id: bavaria.id,
        name: "Nürnberg",
        latitude: 49.45,
        longitude: 11.08,
    })
    .await?;
    let berlin =
        create!(City::factory() { country: &germany, name: "Berlin", latitude: 52.5, longitude: 13.4 }).await?;

    Ok(World {
        germany,
        bavaria,
        nuremberg,
        berlin,
    })
}

async fn meetup(city: &City, name: &str, slug: &str) -> laravel::Result<Meetup> {
    create!(Meetup::factory() {
        city,
        name,
        slug,
        intro: "Monatlicher Stammtisch",
        telegram_link: "https://t.me/x",
        is_active: true,
        attendees_public: true,
        visible_on_map: true,
    })
    .await
}

#[laravel::test(app = page_shape::app)]
async fn the_meetup_list_sorts_by_the_next_date_and_matches_the_contract(app: Application) -> laravel::Result<()> {
    let world = world().await?;
    let without_dates = meetup(&world.berlin, "Berlin", "berlin").await?;
    let later = meetup(&world.berlin, "Spree", "spree").await?;
    let franken = meetup(&world.nuremberg, "Franken", "franken").await?;
    create!(MeetupEvent::factory() { meetup: &later, start: laravel::now().plus(20.days()) }).await?;
    let next = create!(MeetupEvent::factory() {
        meetup: &franken,
        start: laravel::now().plus(2.days()),
        attendees: json!(["id_1|Anna", "anon_x|Bob"]),
        might_attendees: json!(["anon_y|Cleo"]),
    })
    .await?;
    create!(MeetupEvent::factory() { meetup: &franken, start: laravel::now().minus(2.days()) }).await?;
    let austria = create!(Country::factory() { code: "at" }).await?;
    meetup(&create!(City::factory() { country: &austria }).await?, "Wien", "wien").await?;

    let page = app.get("/de/meetups").await.assert_ok().assert_inertia();

    page.component("Meetups/Index")
        .equals("scope", "country")
        .has_count("meetups.data", 3)
        .equals("meetups.data.0.slug", "franken")
        .equals("meetups.data.1.slug", "spree")
        .equals("meetups.data.2.id", without_dates.id)
        .equals("meetups.data.0.url", "http://portal.test/de/meetup/franken")
        .equals("meetups.data.0.city", "Nürnberg")
        .equals("meetups.data.0.country", "Deutschland")
        .equals("meetups.data.0.region", "Bayern")
        .equals("meetups.data.1.region", serde_json::Value::Null)
        .equals("meetups.data.0.next_event.id", next.id)
        .equals(
            "meetups.data.0.next_event.url",
            format!("http://portal.test/de/meetup/franken/event/{}", next.id),
        )
        .equals("meetups.data.0.next_event.attendees", 2)
        .equals("meetups.data.0.next_event.might_attendees", 1)
        .equals("meetups.data.2.next_event", serde_json::Value::Null)
        .equals("meetups.data.0.edit_url", serde_json::Value::Null)
        .equals("meetups.data.0.logo", serde_json::Value::Null)
        .equals("meetups.per_page", 15)
        .equals("regionName", serde_json::Value::Null)
        .equals("regionChooser.allUrl", "http://portal.test/de/meetups")
        .equals("regionChooser.urls.by", "http://portal.test/de/by/meetups")
        .equals("regionChooser.selected", serde_json::Value::Null)
        .equals("calendar.baseUrl", "http://portal.test/stream-calendar")
        .equals(
            "calendar.defaults",
            json!({ "country": "de", "language": "de", "timezone": "Europe/Berlin" }),
        )
        .equals("createUrl", serde_json::Value::Null)
        .equals("countryUrl", "http://portal.test/de/meetups")
        .equals("seo.title", "Bitcoin Meetups - Alle Events");
    page.satisfies("meetups.data.0.next_event.start.iso", |iso: String| {
        iso.ends_with("+01:00") || iso.ends_with("+02:00")
    });
    page_shape::assert_matches_fixture(&page, "Meetups.Index");

    Ok(())
}

#[laravel::test(app = page_shape::app)]
async fn the_region_list_keeps_to_the_region_and_all_meetups_to_none(app: Application) -> laravel::Result<()> {
    let world = world().await?;
    meetup(&world.nuremberg, "Franken", "franken").await?;
    meetup(&world.berlin, "Berlin", "berlin").await?;
    let austria = create!(Country::factory() { code: "at" }).await?;
    meetup(&create!(City::factory() { country: &austria }).await?, "Wien", "wien").await?;

    let region = app.get("/de/by/meetups").await.assert_ok().assert_inertia();
    region
        .component("Meetups/Index")
        .equals("scope", "region")
        .has_count("meetups.data", 1)
        .equals("meetups.data.0.slug", "franken")
        .equals("regionName", "Bayern")
        .equals("regionChooser.selected", "by");
    page_shape::assert_matches_fixture(&region, "Meetups.Index");

    app.get("/de/all-meetups")
        .await
        .assert_inertia()
        .equals("scope", "all")
        .has_count("meetups.data", 3);
    app.get("/at/meetups")
        .await
        .assert_inertia()
        .equals("regionChooser", serde_json::Value::Null)
        .has_count("meetups.data", 1);
    // The calendar picker keeps a listed country of the URL, in any case, over the domain's.
    app.get("/AT/meetups")
        .await
        .assert_inertia()
        .equals("calendar.defaults.country", "at");
    app.get("/de/xy/meetups").await.assert_not_found();
    app.get("/de/BY/meetups").await.assert_not_found();
    let _ = world.germany;
    let _ = world.bavaria;

    Ok(())
}

#[laravel::test(app = page_shape::app)]
async fn the_search_filters_by_name_and_survives_paging(app: Application) -> laravel::Result<()> {
    let world = world().await?;
    for index in 0..17 {
        meetup(&world.berlin, &format!("Bitcoin {index}"), &format!("bitcoin-{index}")).await?;
    }
    meetup(&world.berlin, "Andere", "andere").await?;

    app.get("/de/meetups?search=bitcoin")
        .await
        .assert_inertia()
        .equals("search", "bitcoin")
        .equals("meetups.total", 17)
        .equals("meetups.last_page", 2)
        .satisfies("meetups.next_page_url", |url: String| {
            url.contains("search=bitcoin") && url.contains("page=2")
        });

    Ok(())
}

#[laravel::test(app = page_shape::app)]
async fn a_leader_gets_the_edit_and_new_date_links(app: Application) -> laravel::Result<()> {
    let world = world().await?;
    let franken = meetup(&world.nuremberg, "Franken", "franken").await?;
    let leader = User::factory().create().await?;
    franken.leaders().attach(&leader).await?;
    let creator = User::factory().create().await?;
    let own = create!(Meetup::factory() { city: &world.berlin, created_by: creator.id }).await?;

    app.get("/de/meetups")
        .acting_as(&leader)
        .await
        .assert_inertia()
        .equals(
            "meetups.data.0.edit_url",
            format!("http://portal.test/de/meetup-edit/{}", franken.id),
        )
        .equals(
            "meetups.data.0.create_event_url",
            format!("http://portal.test/de/meetup/{}/events/create", franken.id),
        )
        .equals("createUrl", "http://portal.test/de/meetup-create")
        .satisfies("auth.user", |user: serde_json::Value| user["id"] == leader.id);
    app.get("/de/meetups")
        .acting_as(&creator)
        .await
        .assert_inertia()
        .satisfies("meetups.data", |rows: Vec<serde_json::Value>| {
            rows.iter().all(|row| {
                let mine = row["id"] == own.id;
                row["edit_url"].is_string() == mine && row["create_event_url"].is_null()
            })
        });

    Ok(())
}

/// The lwwcas country data the PHP map centred on: Germany's point is Berlin there.
async fn germany_coordinates() -> laravel::Result<()> {
    use laravel::db::{self, values};

    db::table("lc_regions")
        .insert(values! { id: 1, iso_alpha_2: "EU", icao: "EU", iucn: "EU", tdwg: "EU" })
        .await?;
    db::table("lc_countries")
        .insert(values! {
            id: 1,
            lc_region_id: 1,
            uid: "01HZZZZZZZZZZZZZZZZZZZZZZZ",
            official_name: "Germany",
            iso_alpha_2: "DE",
            iso_alpha_3: "DEU",
        })
        .await?;
    db::table("lc_countries_coordinates")
        .insert(values! { lc_country_id: 1, latitude: "52.5200", longitude: "13.4050" })
        .await?;

    Ok(())
}

#[laravel::test(app = page_shape::app)]
async fn the_map_marks_the_country_meetups_with_their_next_date(app: Application) -> laravel::Result<()> {
    let world = world().await?;
    germany_coordinates().await?;
    let franken = meetup(&world.nuremberg, "Franken", "franken").await?;
    let next = create!(MeetupEvent::factory() {
        meetup: &franken,
        start: laravel::now().plus(3.days()),
        location: "Kneipe",
        osm_type: "node",
        osm_id: 42,
        osm_name: "Zur Post",
        attendees: json!(["id_1|Anna"]),
    })
    .await?;
    let hidden = create!(Meetup::factory() { city: &world.berlin, attendees_public: false }).await?;
    create!(MeetupEvent::factory() { meetup: &hidden, start: laravel::now().plus(1.day()), attendees: json!(["anon_a|A"]) })
        .await?;
    let austria = create!(Country::factory() { code: "at" }).await?;
    meetup(&create!(City::factory() { country: &austria }).await?, "Wien", "wien").await?;

    let page = app.get("/de/map").await.assert_ok().assert_inertia();

    page.component("Meetups/Map")
        .equals("scope", "country")
        .equals("center", json!({ "latitude": 52.52, "longitude": 13.405 }))
        .equals("zoom", 6)
        .has_count("meetups", 2)
        .equals("meetups.0.slug", "franken")
        .equals("meetups.0.latitude", 49.45)
        .equals("meetups.0.intro", "Monatlicher Stammtisch")
        .equals("meetups.0.url", "http://portal.test/de/meetup/franken")
        .equals(
            "meetups.0.next_event.url",
            format!("http://portal.test/de/meetup/franken/event/{}", next.id),
        )
        .equals("meetups.0.next_event.osm_name", "Zur Post")
        .equals("meetups.0.next_event.attendees", 1)
        .equals("meetups.1.next_event.attendees", 0)
        .equals("regionChooser.urls.by", "http://portal.test/de/by/map");
    page_shape::assert_matches_fixture(&page, "Meetups.Map");

    Ok(())
}

#[laravel::test(app = page_shape::app)]
async fn the_world_and_region_maps_center_and_filter_like_the_php_map(app: Application) -> laravel::Result<()> {
    let world = world().await?;
    meetup(&world.nuremberg, "Franken", "franken").await?;
    meetup(&world.berlin, "Berlin", "berlin").await?;
    let austria = create!(Country::factory() { code: "at" }).await?;
    meetup(&create!(City::factory() { country: &austria }).await?, "Wien", "wien").await?;

    app.get("/de/map-world")
        .await
        .assert_inertia()
        .equals("scope", "world")
        .equals("center", json!({ "latitude": 20.0, "longitude": 10.0 }))
        .equals("zoom", 3)
        .has_count("meetups", 3)
        .satisfies("meetups", |markers: Vec<serde_json::Value>| {
            markers.iter().any(|marker| {
                marker["url"]
                    .as_str()
                    .is_some_and(|url| url.contains("/at/meetup/wien"))
            })
        });
    let region = app.get("/de/by/map").await.assert_ok().assert_inertia();
    region
        .equals("scope", "region")
        .equals("center", json!({ "latitude": 51.165691, "longitude": 10.451526 }))
        .equals("zoom", 3)
        .has_count("meetups", 1)
        .equals("regionChooser.selected", "by");
    page_shape::assert_matches_fixture(&region, "Meetups.Map");
    app.get("/de/zz/map").await.assert_not_found();

    Ok(())
}

#[laravel::test(app = page_shape::app)]
async fn the_meetup_list_runs_as_many_queries_for_many_rows_as_for_few(app: Application) -> laravel::Result<()> {
    let world = world().await?;
    let viewer = User::factory().create().await?;
    let queries = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&queries);
    db::listen(move |_| {
        counter.fetch_add(1, Ordering::Relaxed);
    });

    let mut counts = Vec::new();
    for round in 0..2 {
        for n in 0..3 {
            let slug = format!("meetup-{round}-{n}");
            let row = create!(Meetup::factory() { city: &world.nuremberg, slug }).await?;
            if n == 0 {
                row.leaders().attach(&viewer).await?;
            }
            create!(MeetupEvent::factory() { meetup: &row, start: laravel::now().plus((n + 1).days()) }).await?;
        }
        queries.store(0, Ordering::Relaxed);
        app.get("/de/meetups")
            .acting_as(&viewer)
            .await
            .assert_inertia()
            .has_count("meetups.data", 3 * (round + 1));
        counts.push(queries.load(Ordering::Relaxed));
    }

    assert_eq!(counts[0], counts[1], "queries for 3 and for 6 rows");
    Ok(())
}

/// Every URL-like string in the page's props, by walking the JSON.
fn urls_in(value: &serde_json::Value, found: &mut Vec<String>) {
    match value {
        serde_json::Value::String(text) if text.starts_with('/') || text.starts_with("http") => {
            found.push(text.clone())
        }
        serde_json::Value::Array(items) => items.iter().for_each(|item| urls_in(item, found)),
        serde_json::Value::Object(fields) => fields.values().for_each(|field| urls_in(field, found)),
        _ => {}
    }
}

#[laravel::test(app = page_shape::app)]
async fn a_crafted_country_stays_a_path_segment_in_every_url(app: Application) -> laravel::Result<()> {
    let world = world().await?;
    let franken = meetup(&world.nuremberg, "Franken", "franken").await?;
    create!(MeetupEvent::factory() { meetup: &franken, start: laravel::now().plus(1.day()) }).await?;
    // Past the country binder, which wants a country carrying the decoded segment.
    create!(Country::factory() { code: "\\evil.com" }).await?;

    for path in ["/%5Cevil.com/meetups", "/%5Cevil.com/meetup/franken"] {
        let html = app.get(path).await.assert_ok().text();
        let marker = r#"type="application/json">"#;
        let start = html.find(marker).expect("page data") + marker.len();
        let page: serde_json::Value =
            serde_json::from_str(&html[start..start + html[start..].find("</script>").unwrap()])?;

        let mut urls = Vec::new();
        urls_in(&page, &mut urls);
        assert!(urls.iter().any(|url| url.contains("%5Cevil.com")), "{path}: {urls:?}");
        for url in &urls {
            assert!(!url.starts_with("//") && !url.contains("/\\"), "{path}: {url}");
        }
    }

    Ok(())
}

/// Issue #157 and `upcomingEvent()`'s `ofMany(['start' => 'min', 'id' => 'min'])`: the list and the
/// map carry the next date's own title, and of two dates at the same start the older row is next.
#[laravel::test]
async fn the_next_date_is_the_earliest_and_carries_its_title(app: Application) -> laravel::Result<()> {
    let world = world().await?;
    let erfurt = meetup(&world.berlin, "Bitcoin Meetup Erfurt", "erfurt").await?;
    let start = laravel::now().plus(2.days());
    create!(MeetupEvent::factory() { meetup: &erfurt, start: laravel::now().minus(1.days()) }).await?;
    let first =
        create!(MeetupEvent::factory() { meetup: &erfurt, start: start.clone(), title: Some("Einsteigerabend") })
            .await?;
    create!(MeetupEvent::factory() { meetup: &erfurt, start: start, title: Some("Zweiter") }).await?;

    app.get("/de/meetups")
        .await
        .assert_inertia()
        .equals("meetups.data.0.next_event.id", first.id)
        .equals("meetups.data.0.next_event.title", "Einsteigerabend");
    app.get("/de/map")
        .await
        .assert_inertia()
        .equals("meetups.0.next_event.title", "Einsteigerabend");

    Ok(())
}

/// The list and the map read a next date titled `"0"` as untitled, as `$event->title ?:` does.
#[laravel::test]
async fn a_next_date_titled_zero_is_untitled(app: Application) -> laravel::Result<()> {
    let world = world().await?;
    let erfurt = meetup(&world.berlin, "Bitcoin Meetup Erfurt", "erfurt").await?;
    create!(MeetupEvent::factory() { meetup: &erfurt, start: laravel::now().plus(2.days()), title: Some("0") }).await?;

    app.get("/de/meetups")
        .await
        .assert_inertia()
        .equals("meetups.data.0.next_event.title", Value::Null);
    app.get("/de/map")
        .await
        .assert_inertia()
        .equals("meetups.0.next_event.title", Value::Null);

    Ok(())
}

/// `MeetupAccessorQueryTest`: the list costs as many queries for 3 meetups as for 17.
#[laravel::test]
async fn the_meetup_list_takes_the_same_number_of_queries_for_3_and_17_meetups(
    app: Application,
) -> laravel::Result<()> {
    let world = world().await?;
    let queries = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&queries);
    db::listen(move |_| {
        counter.fetch_add(1, Ordering::Relaxed);
    });

    let mut counts = Vec::new();
    for (round, size) in [3, 17].into_iter().enumerate() {
        for index in 0..size {
            let slug = format!("runde-{round}-{index}");
            let created = meetup(&world.berlin, &slug, &slug).await?;
            create!(MeetupEvent::factory() { meetup: &created, start: laravel::now().plus(2.days()) }).await?;
        }
        queries.store(0, Ordering::Relaxed);
        app.get("/de/meetups").await.assert_ok();
        counts.push(queries.load(Ordering::Relaxed));
    }

    assert_eq!(counts[0], counts[1], "queries for 3 and for 17 meetups");
    Ok(())
}

/// `MeetupShortNameTest` and `MeetupNavigationAffordancesTest`: the list links a meetup by its name
/// without a leading "Einundzwanzig"; `name` stays whole for the aria-label and the title.
#[laravel::test]
async fn the_list_names_meetups_without_the_einundzwanzig_prefix(app: Application) -> laravel::Result<()> {
    let world = world().await?;
    let cases = [
        ("Einundzwanzig Hamburg", "Hamburg"),
        ("EINUNDZWANZIG WÜRZBURG", "WÜRZBURG"),
        ("Einundzwanzig-Konstanz", "Konstanz"),
        ("Einundzwanzig :  Lübeck", "Lübeck"),
        ("BitcoinWalk Augsburg", "BitcoinWalk Augsburg"),
        ("Einundzwanzigste Runde", "Einundzwanzigste Runde"),
        ("21Neumarkt", "21Neumarkt"),
        ("Einundzwanzig", "Einundzwanzig"),
        ("Orange Lounge Einundzwanzig", "Orange Lounge Einundzwanzig"),
    ];
    for (index, (name, _)) in cases.iter().enumerate() {
        meetup(&world.berlin, name, &format!("kurz-{index}")).await?;
    }

    let page = app.get("/de/meetups").await.assert_inertia();
    let rows = page.page().props["meetups"]["data"].as_array().unwrap().clone();
    for (index, (name, shown)) in cases.iter().enumerate() {
        let row = rows
            .iter()
            .find(|row| row["slug"] == format!("kurz-{index}"))
            .expect("listed");
        // The stored name is a label already: `NormalizesText` collapsed the double space.
        assert_eq!(row["name"], app::php::label(name), "{name}");
        assert_eq!(row["short_name"], *shown, "{name}");
    }

    Ok(())
}
