use app::models::{Country, Media, SelfHostedService, SelfHostedServiceType, Tag, User};
use laravel::model::create;
use laravel::storage;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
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

fn relay() -> Value {
    json!({
        "name": "Mein Relay",
        "type": "nostr_relay_server",
        "intro": "Ein Relay für alle.",
        "url_clearnet": "wss://relay.example",
        "url_onion": null,
        "url_i2p": null,
        "url_pkdns": null,
        "ip": null,
        "contact": "Signal: @relay",
        "anonymous": true,
    })
}

async fn owned_service(owner: &User) -> laravel::Result<SelfHostedService> {
    create!(SelfHostedService::factory() {
        name: "Mempool Franken",
        slug: "mempool-franken",
        url_clearnet: "https://mempool.example",
        created_by: owner.id,
    })
    .await
}

#[laravel::test]
async fn the_create_form_is_for_signed_in_users_of_a_known_country(app: Application) -> laravel::Result<()> {
    create!(Country::factory() { code: "de" }).await?;
    let user = User::factory().create().await?;

    app.get("/de/service-create").await.assert_redirect_to(app_url("login"));
    app.get("/xx/service-create").acting_as(&user).await.assert_not_found();
    app.get("/de/service-create")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Services/Form")
        .equals("service", Value::Null)
        .equals("form.type", Value::Null)
        .equals("form.anonymous", false)
        .equals("urls.submit", app_url("de/services"))
        .equals("seo.title", "Neuen Service erstellen");

    Ok(())
}

#[laravel::test]
async fn a_service_is_created_with_a_unique_slug(app: Application) -> laravel::Result<()> {
    create!(Country::factory() { code: "de" }).await?;
    create!(SelfHostedService::factory() { slug: "mein-relay" }).await?;
    let user = User::factory().create().await?;

    inertia(app.post("/de/services"), relay())
        .acting_as(&user)
        .await
        .assert_redirect_to(app_url("de/services"))
        .assert_session_has("status", "Service erfolgreich erstellt!");

    let service = SelfHostedService::query()
        .filter(SelfHostedService::name.eq("Mein Relay"))
        .first()
        .await?
        .expect("created");
    assert_eq!(service.slug, "mein-relay-1");
    assert_eq!(service.kind, SelfHostedServiceType::NostrRelayServer);
    assert_eq!(service.created_by, Some(user.id));
    assert!(service.anon);
    assert_eq!(service.contact.as_deref(), Some("Signal: @relay"));

    Ok(())
}

#[laravel::test]
async fn invalid_fields_are_reported(app: Application) -> laravel::Result<()> {
    create!(Country::factory() { code: "de" }).await?;
    let user = User::factory().create().await?;
    let mut body = relay();
    body["name"] = Value::Null;
    body["url_clearnet"] = json!("not a url");
    body["ip"] = json!("300.1.1.1");

    inertia(app.post("/de/services"), body)
        .acting_as(&user)
        .await
        .assert_invalid(&["name", "url_clearnet", "ip"]);
    assert_eq!(SelfHostedService::query().count().await?, 0);

    Ok(())
}

/// The PHP form's `validateAtLeastOneUrl()` threw an empty ValidationException, so it saved
/// nothing and said nothing (P8 repair).
#[laravel::test]
async fn without_any_address_the_form_says_one_is_needed(app: Application) -> laravel::Result<()> {
    create!(Country::factory() { code: "de" }).await?;
    let owner = User::factory().create().await?;
    let service = owned_service(&owner).await?;
    let mut body = relay();
    body["url_clearnet"] = json!("");
    body["url_pkdns"] = json!("0");

    inertia(app.post("/de/services"), body)
        .acting_as(&owner)
        .await
        .assert_invalid_messages(&[("url_clearnet", "Mindestens eine URL oder IP muss angegeben werden.")])
        .assert_session_missing("status");
    assert_eq!(SelfHostedService::query().count().await?, 1);

    inertia(
        app.put(format!("/de/service-edit/{}", service.id)),
        json!({ "url_clearnet": null }),
    )
    .acting_as(&owner)
    .await
    .assert_invalid(&["url_clearnet"]);
    let service = SelfHostedService::find(service.id).await?.unwrap();
    assert_eq!(service.url_clearnet.as_deref(), Some("https://mempool.example"));

    Ok(())
}

/// The PHP app failed on the enum before validating, with a 500 (P8 repair).
#[laravel::test]
async fn an_unknown_type_is_a_validation_error(app: Application) -> laravel::Result<()> {
    create!(Country::factory() { code: "de" }).await?;
    let user = User::factory().create().await?;
    let mut body = relay();
    body["type"] = json!("nope");

    inertia(app.post("/de/services"), body)
        .acting_as(&user)
        .await
        .assert_invalid(&["type"]);
    assert_eq!(SelfHostedService::query().count().await?, 0);

    let mut body = relay();
    body["type"] = json!(null);
    inertia(app.post("/de/services"), body)
        .acting_as(&user)
        .await
        .assert_invalid(&["type"]);

    Ok(())
}

#[laravel::test]
async fn only_the_creator_edits_a_service(app: Application) -> laravel::Result<()> {
    create!(Country::factory() { code: "de" }).await?;
    let owner = User::factory().create().await?;
    let service = owned_service(&owner).await?;
    let path = format!("/de/service-edit/{}", service.id);

    app.get(&path)
        .acting_as(&User::factory().create().await?)
        .await
        .assert_forbidden();
    inertia(app.put(&path), json!({ "intro": "fremd" }))
        .acting_as(&User::factory().create().await?)
        .await
        .assert_forbidden();

    app.get(&path)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Services/Form")
        .equals("service.name", "Mempool Franken")
        .equals("form.type", "mempool")
        .equals("form.url_clearnet", "https://mempool.example")
        .equals("urls.cancel", app_url("de/service/mempool-franken"))
        .equals("seo.title", "Service bearbeiten");

    Ok(())
}

#[laravel::test]
async fn an_update_keeps_the_fields_it_does_not_send(app: Application) -> laravel::Result<()> {
    create!(Country::factory() { code: "de" }).await?;
    let owner = User::factory().create().await?;
    let service = owned_service(&owner).await?;
    let path = format!("/de/service-edit/{}", service.id);

    inertia(app.put(&path), json!({ "name": "Mempool Nürnberg", "intro": "Neu." }))
        .acting_as(&owner)
        .await
        .assert_redirect_to(app_url(&path[1..]))
        .assert_session_has("status", "Service erfolgreich aktualisiert!");

    let service = SelfHostedService::find(service.id).await?.expect("kept");
    assert_eq!(service.name, "Mempool Nürnberg");
    assert_eq!(service.slug, "mempool-franken");
    assert_eq!(service.intro.as_deref(), Some("Neu."));
    assert_eq!(service.url_clearnet.as_deref(), Some("https://mempool.example"));

    Ok(())
}

#[laravel::test]
async fn the_creator_deletes_a_service_with_its_tags_and_logo(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    create!(Country::factory() { code: "de" }).await?;
    let owner = User::factory().create().await?;
    let service = owned_service(&owner).await?;
    let tag = Tag::factory().create().await?;
    service.tags().attach(vec![tag.id]).await?;
    let logo = create!(Media::factory() { model: &service }).await?;
    storage::disk("public")?
        .put(&format!("{}/{}", logo.id, logo.file_name), b"logo".to_vec())
        .await?;

    app.get("/de/service/mempool-franken")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("deleteUrl", app_url("de/service/mempool-franken"));
    app.get("/de/service/mempool-franken")
        .acting_as(&User::factory().create().await?)
        .await
        .assert_inertia()
        .equals("deleteUrl", Value::Null);
    app.delete("/de/service/mempool-franken")
        .acting_as(&User::factory().create().await?)
        .await
        .assert_forbidden();

    app.delete("/de/service/mempool-franken")
        .acting_as(&owner)
        .await
        .assert_redirect_to(app_url("de/services"))
        .assert_session_has("status", "Service erfolgreich gelöscht!");

    assert!(SelfHostedService::find(service.id).await?.is_none());
    assert!(Media::find(logo.id).await?.is_none());
    assert_eq!(Tag::query().count().await?, 1);
    assert_eq!(laravel::db::table("taggables").count().await?, 0);
    disk.assert_missing(&format!("{}/{}", logo.id, logo.file_name)).await;

    Ok(())
}

/// A URL of exactly `length` characters.
fn url_of_length(length: usize) -> String {
    let prefix = "https://example.com/";
    format!("{prefix}{}", "a".repeat(length - prefix.len()))
}

/// The PHP app's `ServiceForm` (fd926e8): every address takes the 2048 of its widened column.
#[laravel::test]
async fn every_address_takes_2048_characters_when_created_or_edited(app: Application) -> laravel::Result<()> {
    create!(Country::factory() { code: "de" }).await?;
    let owner = User::factory().create().await?;
    let service = owned_service(&owner).await?;
    let edit = format!("/de/service-edit/{}", service.id);
    let addresses = ["url_clearnet", "url_onion", "url_i2p", "url_pkdns"];
    let body = |length: usize| {
        let mut body = relay();
        for field in addresses {
            body[field] = json!(url_of_length(length));
        }
        body
    };

    for request in [app.post("/de/services"), app.put(&edit)] {
        inertia(request, body(2049))
            .acting_as(&owner)
            .await
            .assert_invalid(&addresses);
    }
    inertia(app.post("/de/services"), body(2048))
        .acting_as(&owner)
        .await
        .assert_session_has("status", "Service erfolgreich erstellt!");
    inertia(app.put(&edit), body(2048))
        .acting_as(&owner)
        .await
        .assert_session_has("status", "Service erfolgreich aktualisiert!");
    let saved = SelfHostedService::query().get().await?;
    assert_eq!(saved.len(), 2);
    for service in saved {
        for address in [
            &service.url_clearnet,
            &service.url_onion,
            &service.url_i2p,
            &service.url_pkdns,
        ] {
            assert_eq!(address.as_deref().map(str::len), Some(2048), "{}", service.name);
        }
    }

    Ok(())
}
