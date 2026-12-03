mod fake_relay;

use std::sync::LazyLock;

use app::login::nostr_profile::{self, FetchNostrProfile, NostrProfile};
use app::models::User;
use fake_relay::{FakeRelay, dead_relay, npub, pubkey, signed, test_key};
use k256::schnorr::SigningKey;
use laravel::Application;
use laravel::http::client;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::Value;
use sha2::{Digest, Sha256};

const T: i64 = 1_700_000_000;

/// An event that names `claimed` as its author, with a correct id, but signed by `signer`.
fn forged_signature(claimed: &SigningKey, signer: &SigningKey, content: &str) -> Value {
    let mut event = signed(claimed, 0, T + 500, content);
    let id = Sha256::digest(serde_json::to_string(&json!([0, pubkey(claimed), T + 500, 0, [], content])).unwrap());
    event["sig"] = json!(hex::encode(signer.sign_raw(&id, &[0; 32]).unwrap().to_bytes()));
    event
}

/// An event whose content no longer matches its id.
fn tampered(key: &SigningKey, content: &str) -> Value {
    let mut event = signed(key, 0, T + 500, r#"{"name":"Original"}"#);
    event["content"] = json!(content);
    event
}

// The link-identity wizard: `fetch` asks the three profile relays and takes the first in order
// that has a profile which is really the requested key's.

static SATOSHI: LazyLock<SigningKey> = LazyLock::new(test_key);
static HAL: LazyLock<SigningKey> = LazyLock::new(test_key);
static MALLORY: LazyLock<SigningKey> = LazyLock::new(test_key);

static FIRST: LazyLock<FakeRelay> = LazyLock::new(|| {
    FakeRelay::serving(vec![
        tampered(&SATOSHI, r#"{"name":"Tampered"}"#),
        forged_signature(&SATOSHI, &MALLORY, r#"{"name":"Forged"}"#),
        signed(&SATOSHI, 1, T, r#"{"name":"A note, not a profile"}"#),
        signed(&MALLORY, 0, T, r#"{"name":"Mallory, sent whatever the filter"}"#),
        signed(&HAL, 0, T, r#"{"name":"Hal on the first relay"}"#),
    ])
});

static SECOND: LazyLock<FakeRelay> = LazyLock::new(|| {
    FakeRelay::serving(vec![
        signed(
            &SATOSHI,
            0,
            T,
            r#"{"display_name":"Satoshi","name":"satoshi","about":"Chancellor","picture":"https://example.com/s.png","nip05":"s@example.com","lud16":null,"lud06":"lnurl1xyz","website":21}"#,
        ),
        signed(&HAL, 0, T + 100, r#"{"name":"Hal on the second relay"}"#),
    ])
});

fn wizard_app() -> Application {
    app::testing::configure()
        .with_env(
            "NOSTR_PROFILE_RELAYS",
            format!("{}, {} ,{}", dead_relay(), FIRST.url, SECOND.url),
        )
        .create()
}

#[laravel::test(app = wizard_app)]
async fn the_wizard_reads_the_first_genuine_profile_in_relay_order(_app: Application) -> laravel::Result<()> {
    let profile = nostr_profile::fetch(&npub(&SATOSHI)).await?;

    assert_eq!(
        profile,
        Some(NostrProfile {
            name: Some("Satoshi".into()),
            about: Some("Chancellor".into()),
            picture: Some("https://example.com/s.png".into()),
            nip05: Some("s@example.com".into()),
            lud16: Some("lnurl1xyz".into()),
            website: Some("21".into()),
        }),
        "the tampered, forged, kind-1 and foreign events on the first relay don't count"
    );
    let filter = json!({ "authors": [pubkey(&SATOSHI)], "kinds": [0], "limit": 1 });
    assert!(SECOND.filters().contains(&filter));

    // Configured order decides, not the newer copy on the later relay.
    let hal = nostr_profile::fetch(&npub(&HAL)).await?.unwrap();
    assert_eq!(hal.name.as_deref(), Some("Hal on the first relay"));

    assert_eq!(nostr_profile::fetch(&npub(&test_key())).await?, None);
    assert_eq!(nostr_profile::fetch("npub1notakey").await?, None);

    Ok(())
}

#[laravel::test]
async fn without_relays_the_wizard_offers_no_profile(_app: Application) -> laravel::Result<()> {
    assert_eq!(nostr_profile::fetch(&npub(&test_key())).await?, None);

    Ok(())
}

// `store_photo`: only an image from a public address, without redirects, under a fresh name.

#[laravel::test]
async fn a_public_image_is_stored_under_a_fresh_name(_app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let http = client::fake()
        .with(
            "203.0.113.10/*",
            client::response()
                .header("content-type", "Image/PNG; charset=binary")
                .body(&b"\x89PNG photo"[..]),
        )
        .with(
            "203.0.113.11/*",
            client::response().header("content-type", "image/jpg").body("jpeg"),
        );

    let png = nostr_profile::store_photo("http://203.0.113.10/me.png").await?.unwrap();
    let jpg = nostr_profile::store_photo("HTTPS://203.0.113.11/me").await?.unwrap();

    let name = png
        .strip_prefix("profile-photos/")
        .unwrap()
        .strip_suffix(".png")
        .unwrap();
    assert_eq!(name.len(), 36, "a UUID names the file: {png}");
    assert!(jpg.starts_with("profile-photos/") && jpg.ends_with(".jpg"), "{jpg}");
    assert_ne!(png, jpg);
    disk.assert_contents(&png, b"\x89PNG photo").await;
    disk.assert_contents(&jpg, b"jpeg").await;
    http.assert_sent(|request| request.url() == "http://203.0.113.10/me.png");

    Ok(())
}

#[laravel::test]
async fn private_hosts_and_other_schemes_are_never_requested(_app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let http = client::fake();

    for url in [
        "http://127.0.0.1/me.png",
        "http://10.0.0.1/me.png",
        "https://192.168.1.2/me.png",
        "http://169.254.169.254/latest/meta-data",
        "http://100.64.0.1/me.png",
        "http://[::1]/me.png",
        "http://[fd00::1]/me.png",
        "ftp://203.0.113.10/me.png",
        "file:///etc/passwd",
        "data:image/png;base64,AAAA",
        "not a url",
        "",
    ] {
        assert_eq!(nostr_profile::store_photo(url).await?, None, "{url}");
    }
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn redirects_errors_and_non_images_store_nothing(_app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let oversized = vec![0u8; (10 << 20) + 1];
    let http = client::fake()
        .with(
            "203.0.113.20/*",
            client::response()
                .status(302)
                .header("location", "http://127.0.0.1/me.png"),
        )
        .with(
            "203.0.113.21/*",
            client::response().status(404).header("content-type", "image/png"),
        )
        .with(
            "203.0.113.22/*",
            client::response().header("content-type", "text/html").body("<svg/>"),
        )
        .with(
            "203.0.113.23/*",
            client::response().header("content-type", "image/png").body(oversized),
        )
        .with("203.0.113.24/*", client::failed_connection())
        .with("203.0.113.25/*", client::response().body("no content type"));

    for host in 20..=25 {
        let url = format!("http://203.0.113.{host}/me.png");
        assert_eq!(nostr_profile::store_photo(&url).await?, None, "{url}");
    }
    http.assert_sent_count(6);

    Ok(())
}

// `FetchNostrProfileJob`: after a Nostr login, or for everyone, the kind-0 name and photo.

static ALICE: LazyLock<SigningKey> = LazyLock::new(test_key);
static BOB: LazyLock<SigningKey> = LazyLock::new(test_key);
static DAVE: LazyLock<SigningKey> = LazyLock::new(test_key);
static ERIN: LazyLock<SigningKey> = LazyLock::new(test_key);

static SYNC: LazyLock<FakeRelay> = LazyLock::new(|| {
    FakeRelay::serving(vec![
        signed(
            &ALICE,
            0,
            T - 100,
            r#"{"name":"Alice (old)","picture":"http://203.0.113.30/old.jpg"}"#,
        ),
        signed(
            &ALICE,
            0,
            T,
            r#"{"name":"Alice","picture":"http://203.0.113.30/alice.jpg"}"#,
        ),
        forged_signature(
            &ALICE,
            &MALLORY,
            r#"{"name":"Forged","picture":"http://203.0.113.30/f.jpg"}"#,
        ),
        signed(
            &ALICE,
            1,
            T + 900,
            r#"{"name":"A note","picture":"http://203.0.113.30/n.jpg"}"#,
        ),
        signed(&BOB, 0, T, r#"{"name":"Bob without a picture"}"#),
        signed(&DAVE, 0, T, r#"{"name":"","picture":"http://10.0.0.5/dave.png"}"#),
        signed(
            &ERIN,
            0,
            T,
            r#"{"name":"Erin","picture":"http://203.0.113.30/erin.jpg"}"#,
        ),
    ])
});

fn sync_app() -> Application {
    app::testing::configure()
        .with_env("NOSTR_PROFILE_SYNC_RELAYS", format!("{},{}", dead_relay(), SYNC.url))
        .create()
}

fn photo_server() -> client::HttpFake {
    client::fake().with(
        "203.0.113.30/*",
        client::response().header("content-type", "image/jpeg").body("jpeg"),
    )
}

#[laravel::test(app = sync_app)]
async fn a_login_copies_the_users_newest_genuine_profile(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    disk.put("profile-photos/previous.jpg", "old").await?;
    let http = photo_server();
    let alice = create!(User::factory() {
        name: "alice",
        nostr: Some(npub(&ALICE)),
        profile_photo_path: Some("profile-photos/previous.jpg".to_owned()),
    })
    .await?;
    let erin = create!(User::factory() { name: "erin", nostr: Some(npub(&ERIN)) }).await?;

    app.job(FetchNostrProfile::for_user(&alice)).await.assert_succeeded();

    let alice = User::find(alice.id).await?.unwrap();
    assert_eq!(alice.name, "Alice");
    let photo = alice.profile_photo_path.unwrap();
    assert!(
        photo.starts_with("profile-photos/") && photo.ends_with(".jpg"),
        "{photo}"
    );
    disk.assert_contents(&photo, b"jpeg").await;
    disk.assert_missing("profile-photos/previous.jpg").await;
    http.assert_sent_count(1);
    http.assert_sent(|request| request.url() == "http://203.0.113.30/alice.jpg");
    assert!(
        SYNC.filters()
            .contains(&json!({ "authors": [pubkey(&ALICE)], "kinds": [0] }))
    );

    // The relay sent Erin's profile too, but this login asked for Alice's only.
    assert_eq!(User::find(erin.id).await?.unwrap().name, "erin");

    Ok(())
}

#[laravel::test(app = sync_app)]
async fn the_sync_updates_everyone_with_a_pictured_profile(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let _http = photo_server();
    let alice = create!(User::factory() { name: "alice", nostr: Some(npub(&ALICE)) }).await?;
    let bob = create!(User::factory() { name: "bob", nostr: Some(npub(&BOB)) }).await?;
    let dave = create!(User::factory() { name: "dave", nostr: Some(npub(&DAVE)) }).await?;
    let erin = create!(User::factory() { name: "erin", nostr: Some(npub(&ERIN)) }).await?;
    // swentel threw on this npub and failed the whole job.
    create!(User::factory() { name: "broken", nostr: Some("npub1garbage".to_owned()) }).await?;

    app.job(FetchNostrProfile::for_everyone()).await.assert_succeeded();

    let user = |id| async move { User::find(id).await.map(Option::unwrap) };
    assert_eq!(user(alice.id).await?.name, "Alice");
    assert!(user(erin.id).await?.profile_photo_path.is_some());
    // No picture: the PHP job skipped the profile entirely, the name included.
    assert_eq!(user(bob.id).await?.name, "bob");
    // The PHP quirk kept for parity: an empty name replaces the user's, though the photo is refused.
    let dave = user(dave.id).await?;
    assert_eq!(dave.name, "");
    assert_eq!(dave.profile_photo_path, None);

    Ok(())
}

#[laravel::test(app = sync_app)]
async fn a_user_without_an_npub_is_left_alone(app: Application) -> laravel::Result<()> {
    let http = photo_server();
    let user = create!(User::factory() { name: "lightning", nostr: None }).await?;

    app.job(FetchNostrProfile::for_user(&user)).await.assert_succeeded();
    app.job(FetchNostrProfile {
        user_id: Some(user.id + 1000),
    })
    .await
    .assert_succeeded();

    assert_eq!(User::find(user.id).await?.unwrap().name, "lightning");
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn the_sync_command_queues_one_job_for_everyone(app: Application) {
    let queue = laravel::queue::fake();

    app.command("nostr:sync-nostr-profiles").await.assert_exit_code(0);

    queue.assert_pushed_times::<FetchNostrProfile>(1);
    queue.assert_pushed_where::<FetchNostrProfile>(|job| job.user_id.is_none());
}

/// A one-connection HTTP server on loopback: it sends `head`, then `chunk` over and over until the
/// client hangs up (or nothing more when `chunk` is empty, keeping the connection open).
async fn one_shot_server(head: &'static str, chunk: &'static [u8]) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/photo.jpg", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut request = [0u8; 4096];
        let _ = socket.read(&mut request).await;
        if socket.write_all(head.as_bytes()).await.is_err() {
            return;
        }
        if chunk.is_empty() {
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
            return;
        }
        while socket.write_all(chunk).await.is_ok() {}
    });

    url
}

async fn capped(url: &str, limit: usize) -> Option<Vec<u8>> {
    let response = client::get(url).stream().await.expect("headers arrive");
    tokio::time::timeout(
        std::time::Duration::from_secs(5),
        nostr_profile::read_capped(response, limit),
    )
    .await
    .expect("the read ends on its own instead of following the body")
    .expect("no transport error")
}

#[laravel::test]
async fn an_endless_photo_body_is_cut_off_at_the_limit(_app: Application) -> laravel::Result<()> {
    let url = one_shot_server(
        "HTTP/1.1 200 OK\r\ncontent-type: image/jpeg\r\nconnection: close\r\n\r\n",
        &[0xff; 1024],
    )
    .await;

    assert_eq!(capped(&url, 64 * 1024).await, None);

    Ok(())
}

#[laravel::test]
async fn a_declared_oversize_photo_is_refused_without_reading_it(_app: Application) -> laravel::Result<()> {
    // The server never sends the promised body: reading it would hang until the timeout.
    let url = one_shot_server(
        "HTTP/1.1 200 OK\r\ncontent-type: image/jpeg\r\ncontent-length: 1000000000\r\n\r\n",
        b"",
    )
    .await;

    assert_eq!(capped(&url, 64 * 1024).await, None);

    Ok(())
}

#[laravel::test]
async fn a_photo_within_the_limit_is_read_whole(_app: Application) -> laravel::Result<()> {
    let url = one_shot_server(
        "HTTP/1.1 200 OK\r\ncontent-type: image/jpeg\r\ncontent-length: 4\r\nconnection: close\r\n\r\njpeg",
        b"",
    )
    .await;

    assert_eq!(capped(&url, 4).await, Some(b"jpeg".to_vec()));

    Ok(())
}
