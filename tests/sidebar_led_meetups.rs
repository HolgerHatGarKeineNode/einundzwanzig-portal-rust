//! The sidebar's list of the meetups the signed-in user leads (PHP #52 for issue #45, restyled in
//! d3917eb), shared with every page as `ledMeetups`.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use app::models::{City, Country, Meetup, MeetupEvent, User};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

mod page_shape;

async fn germany() -> laravel::Result<City> {
    let germany = create!(Country::factory() { code: "de" }).await?;
    create!(City::factory() { country: &germany }).await
}

async fn meetup(city: &City, name: &str, slug: &str) -> laravel::Result<Meetup> {
    create!(Meetup::factory() { city, name, slug }).await
}

#[laravel::test(app = page_shape::app)]
async fn a_leader_sees_the_meetups_they_lead_by_name(app: Application) -> laravel::Result<()> {
    let city = germany().await?;
    let leader = User::factory().create().await?;
    let zwickau = meetup(&city, "Zwickau", "zwickau").await?;
    let wuerzburg = meetup(&city, "EINUNDZWANZIG WÜRZBURG", "wuerzburg").await?;
    let aachen = meetup(&city, "Aachen", "aachen").await?;
    for led in [&zwickau, &wuerzburg, &aachen] {
        led.leaders().attach(&leader).await?;
    }
    // A member who doesn't lead, and a creator without the leader flag, are not "my meetups".
    meetup(&city, "Bamberg", "bamberg").await?.add_member(&leader).await?;
    create!(Meetup::factory() { city: &city, name: "Chemnitz", slug: "chemnitz", created_by: leader.id }).await?;

    app.get("/de/services")
        .acting_as(&leader)
        .await
        .assert_ok()
        .assert_inertia()
        .equals(
            "ledMeetups",
            json!([
                { "name": "Aachen", "short_name": "Aachen", "url": "http://portal.test/de/meetup/aachen", "current": false },
                {
                    "name": "EINUNDZWANZIG WÜRZBURG",
                    "short_name": "WÜRZBURG",
                    "url": "http://portal.test/de/meetup/wuerzburg",
                    "current": false,
                },
                { "name": "Zwickau", "short_name": "Zwickau", "url": "http://portal.test/de/meetup/zwickau", "current": false },
            ]),
        );

    Ok(())
}

#[laravel::test(app = page_shape::app)]
async fn a_guest_and_a_member_who_leads_nothing_get_an_empty_list(app: Application) -> laravel::Result<()> {
    let city = germany().await?;
    let member = User::factory().create().await?;
    let franken = meetup(&city, "Franken", "franken").await?;
    franken.add_member(&member).await?;
    franken.leaders().attach(&User::factory().create().await?).await?;

    app.get("/de/services")
        .await
        .assert_inertia()
        .equals("ledMeetups", json!([]));
    app.get("/de/services")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("ledMeetups", json!([]));

    Ok(())
}

#[laravel::test(app = page_shape::app)]
async fn each_entry_links_to_its_meetups_country_and_lights_only_on_that_meetups_page(
    app: Application,
) -> laravel::Result<()> {
    let city = germany().await?;
    let switzerland = create!(Country::factory() { code: "ch" }).await?;
    let bern = create!(City::factory() { country: &switzerland }).await?;
    let leader = User::factory().create().await?;
    let franken = meetup(&city, "Franken", "franken").await?;
    let bern_meetup = meetup(&bern, "Bern", "bern").await?;
    franken.leaders().attach(&leader).await?;
    bern_meetup.leaders().attach(&leader).await?;
    let event = create!(MeetupEvent::factory() { meetup: &franken, start: laravel::now() }).await?;

    let page = app.get("/de/meetup/franken").acting_as(&leader).await.assert_inertia();
    page.equals("ledMeetups.0.url", "http://portal.test/ch/meetup/bern")
        .equals("ledMeetups.0.current", false)
        .equals("ledMeetups.1.url", "http://portal.test/de/meetup/franken")
        .equals("ledMeetups.1.current", true);
    // A date of the meetup is another page: `routeIs('meetups.landingpage')` fails there.
    app.get(format!("/de/meetup/franken/event/{}", event.id))
        .acting_as(&leader)
        .await
        .assert_inertia()
        .equals("ledMeetups.1.current", false);

    Ok(())
}

#[laravel::test(app = page_shape::app)]
async fn the_list_costs_one_query_however_many_meetups_are_led(app: Application) -> laravel::Result<()> {
    let city = germany().await?;
    let queries = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&queries);
    db::listen(move |_| {
        counter.fetch_add(1, Ordering::Relaxed);
    });

    let mut counts = Vec::new();
    for led in [0, 1, 6] {
        let user = User::factory().create().await?;
        for n in 0..led {
            let slug = format!("meetup-{led}-{n}");
            meetup(&city, &slug, &slug).await?.leaders().attach(&user).await?;
        }
        queries.store(0, Ordering::Relaxed);
        app.get("/de/services")
            .acting_as(&user)
            .await
            .assert_inertia()
            .has_count("ledMeetups", led);
        counts.push(queries.load(Ordering::Relaxed));
    }

    assert_eq!(counts[1], counts[2], "queries for 1 and for 6 led meetups");
    assert_eq!(counts[0], counts[1], "a leader costs no query more than a non-leader");
    Ok(())
}
