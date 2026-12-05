use app::models::{City, Country, Region, SelfHostedService, SelfHostedServiceType, User};
use app::testing::portal_country;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

mod page_shape;

#[laravel::test(app = page_shape::app)]
async fn the_city_list_keeps_to_the_country_and_region(app: Application) -> laravel::Result<()> {
    let germany = create!(Country::factory() { name: "Deutschland", code: "de" }).await?;
    let bavaria = create!(Region::factory() { country: &germany, code: "by", name: "Bayern" }).await?;
    let creator = create!(User::factory() { name: "Stadtpfleger" }).await?;
    create!(City::factory() {
        country: &germany,
        region_id: bavaria.id,
        name: "München",
        population: 1_512_491_i64,
        population_date: "2023-12-31",
        created_by: creator.id,
    })
    .await?;
    let berlin = create!(City::factory() { country: &germany, name: "Berlin" }).await?;
    let austria = create!(Country::factory() { code: "at" }).await?;
    create!(City::factory() { country: &austria, name: "Wien" }).await?;

    let page = app.get("/de/cities").await.assert_ok().assert_inertia();

    page.component("Cities/Index")
        .has_count("cities.data", 2)
        .equals("cities.data.0.name", "Berlin")
        .equals("cities.data.0.region", Value::Null)
        .equals("cities.data.0.edit_url", Value::Null)
        .equals("cities.data.1.name", "München")
        .equals("cities.data.1.country", "Deutschland")
        .equals("cities.data.1.region", "Bayern")
        .equals("cities.data.1.population", 1_512_491)
        .equals("cities.data.1.population_date", "2023-12-31")
        .equals("cities.data.1.created_by", "Stadtpfleger")
        .equals("regionName", Value::Null)
        .equals("regionChooser.urls.by", "http://portal.test/de/by/cities")
        .equals("createUrl", Value::Null)
        .equals("seo.title", "Städteübersicht - Bitcoin Meetups");
    page_shape::assert_matches_fixture(&page, "Cities.Index");

    let region = app.get("/de/by/cities").await.assert_ok().assert_inertia();
    region
        .component("Cities/Index")
        .has_count("cities.data", 1)
        .equals("cities.data.0.name", "München")
        .equals("regionName", "Bayern")
        .equals("regionChooser.selected", "by");
    page_shape::assert_matches_fixture(&region, "Cities.Index");

    app.get("/de/cities?search=ber")
        .await
        .assert_inertia()
        .has_count("cities.data", 1);
    app.get("/at/cities")
        .await
        .assert_inertia()
        .has_count("cities.data", 1)
        .equals("regionChooser", Value::Null);
    app.get("/de/zz/cities").await.assert_not_found();
    app.get("/de/cities")
        .acting_as(&creator)
        .await
        .assert_inertia()
        .equals(
            "cities.data.0.edit_url",
            format!("http://portal.test/de/city-edit/{}", berlin.id),
        )
        .equals("createUrl", "http://portal.test/de/city-create");

    Ok(())
}

#[laravel::test(app = page_shape::app)]
async fn the_service_list_filters_by_type_and_hides_anonymous_creators(app: Application) -> laravel::Result<()> {
    portal_country().await?;
    create!(Country::factory() { code: "at" }).await?;
    let owner = create!(User::factory() { name: "Betreiberin", nostr: "npub1betreiberin" }).await?;
    let relay = create!(SelfHostedService::factory() {
        name: "Relay Nord",
        slug: "relay-nord",
        kind: SelfHostedServiceType::NostrRelayServer,
        url_clearnet: "wss://relay.example",
        created_by: owner.id,
    })
    .await?;
    create!(SelfHostedService::factory() { name: "Anonymer Mempool", slug: "anon-mempool", anon: true, created_by: owner.id }).await?;

    let page = app.get("/de/services").await.assert_ok().assert_inertia();

    page.component("Services/Index")
        .has_count("services.data", 2)
        .equals("services.data.0.name", "Anonymer Mempool")
        .equals("services.data.0.created_by", Value::Null)
        .equals("services.data.0.type", "mempool")
        .equals("services.data.1.url", "http://portal.test/de/service/relay-nord")
        .equals("services.data.1.url_clearnet", "wss://relay.example")
        .equals("services.data.1.created_by.name", "Betreiberin")
        .equals("services.data.1.created_by.nostr", "npub1betreiberin")
        .equals("services.data.1.updated_at", Value::Null)
        .equals("selectedType", Value::Null)
        .equals("createUrl", Value::Null)
        .equals("seo.title", "Self-Hosted Services - Übersicht");
    page_shape::assert_matches_fixture(&page, "Services.Index");

    let filtered = app.get("/at/services?type=nostr_relay_server").await.assert_inertia();
    filtered
        .equals("selectedType", "nostr_relay_server")
        .has_count("services.data", 1)
        .equals("services.data.0.id", relay.id)
        .equals("services.data.0.url", "http://portal.test/at/service/relay-nord")
        .satisfies("services.data.0.created_at.iso", |iso: String| !iso.is_empty());
    page_shape::assert_matches_fixture(&filtered, "Services.Index~filtered");

    app.get("/de/services?type=toaster")
        .await
        .assert_inertia()
        .equals("selectedType", Value::Null)
        .has_count("services.data", 2);
    app.get("/de/services?search=relay")
        .await
        .assert_inertia()
        .has_count("services.data", 1);

    Ok(())
}

#[laravel::test(app = page_shape::app)]
async fn the_service_page_shows_the_entry_and_its_owner_actions(app: Application) -> laravel::Result<()> {
    portal_country().await?;
    let owner = User::factory().create().await?;
    let service = create!(SelfHostedService::factory() {
        name: "Mempool Süd",
        slug: "mempool-sued",
        intro: "Ein öffentlicher Explorer\nohne Logs",
        contact: "admin@sued.example",
        url_onion: "http://sued.onion",
        created_by: owner.id,
    })
    .await?;

    let page = app.get("/de/service/mempool-sued").await.assert_ok().assert_inertia();

    page.component("Services/Landingpage")
        .equals("service.id", service.id)
        .equals("service.type", "mempool")
        .equals("service.intro", "Ein öffentlicher Explorer\nohne Logs")
        .equals("service.contact", "admin@sued.example")
        .equals("service.url_onion", "http://sued.onion")
        .equals("editUrl", Value::Null)
        .equals("deleteUrl", Value::Null)
        .equals("indexUrl", "http://portal.test/de/services")
        .equals("seo.title", "Mempool Süd")
        .equals("seo.description", "Ein öffentlicher Explorer\nohne Logs");
    page_shape::assert_matches_fixture(&page, "Services.Landingpage");

    app.get("/de/service/mempool-sued")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("editUrl", format!("http://portal.test/de/service-edit/{}", service.id));
    app.get(format!("/de/service/{}", service.id)).await.assert_not_found();
    app.get("/de/service/nope").await.assert_not_found();

    Ok(())
}

const NPUB: &str = "npub1sg6plzptd64u62a878hep2kev88swjh3tw00gjsfl8f237lmu63q0uf63m";

/// P8 repair: the PHP lists printed `user.name`, which can hold an e-mail address or a key.
#[laravel::test(app = page_shape::app)]
async fn a_creators_email_address_never_reaches_the_city_and_service_lists(app: Application) -> laravel::Result<()> {
    let germany = create!(Country::factory() { name: "Deutschland", code: "de" }).await?;
    let mailed = create!(User::factory() { name: "satoshi@example.com" }).await?;
    let keyed = create!(User::factory() { name: NPUB }).await?;
    let mailed_with_npub = create!(User::factory() { name: "ops@example.com", nostr: NPUB }).await?;
    create!(City::factory() { country: &germany, name: "Aachen", created_by: mailed.id }).await?;
    create!(City::factory() { country: &germany, name: "Bonn", created_by: keyed.id }).await?;
    create!(SelfHostedService::factory() { name: "A Relay", slug: "a-relay", created_by: mailed.id }).await?;
    create!(SelfHostedService::factory() { name: "B Relay", slug: "b-relay", created_by: mailed_with_npub.id }).await?;

    app.get("/de/cities")
        .await
        .assert_inertia()
        .equals("cities.data.0.created_by", Value::Null)
        .equals("cities.data.1.created_by", "npub1sg6p…f63m");
    app.get("/de/services")
        .await
        .assert_inertia()
        .equals("services.data.0.created_by", Value::Null)
        .equals("services.data.1.created_by.name", "npub1sg6p…f63m");
    app.get("/de/service/a-relay")
        .await
        .assert_inertia()
        .equals("service.created_by", Value::Null);
    for path in [
        "/de/cities",
        "/de/services",
        "/de/service/a-relay",
        "/de/service/b-relay",
    ] {
        let body = app.get(path).await.text();
        assert!(!body.contains("@example.com"), "an address reached {path}");
    }

    Ok(())
}
