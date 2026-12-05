use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use laravel::testing::prelude::*;

const BUNDLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/bootstrap/ssr/app.js");

/// Where the framework's gateway looks for the SSR server. It takes no other address but the one in
/// `public/hot`, the dev server's, so a test can't pick a free port of its own.
const ADDRESS: &str = "127.0.0.1:13714";

/// How long the bundle may take to answer `/health`. It needs about 10 s of startup on a loaded
/// machine (14.6 s measured beside a parallel `cargo test`), so this is a ceiling, not an estimate.
const STARTUP: Duration = Duration::from_secs(60);

/// The SSR bundle, served at [`ADDRESS`] and stopped with the test.
struct SsrServer(Child);

impl SsrServer {
    fn start() -> Self {
        assert!(
            std::path::Path::new(BUNDLE).exists(),
            "no SSR bundle at {BUNDLE}; run `npm run build:ssr` first"
        );
        // A server already listening there, such as `npm run ssr`, would answer instead of this
        // bundle and make the test pass or fail for its own reasons.
        assert!(
            TcpListener::bind(ADDRESS).is_ok(),
            "{ADDRESS} is taken; stop the running SSR server (`npm run ssr`) first"
        );
        let mut server = Self(
            Command::new("node")
                .arg(BUNDLE)
                .stdout(Stdio::null())
                .spawn()
                .expect("node should start the SSR bundle"),
        );
        let started = Instant::now();
        while !healthy() {
            if let Some(status) = server.0.try_wait().expect("the SSR server's status") {
                panic!("the SSR server exited with {status} before it served {ADDRESS}");
            }
            assert!(
                started.elapsed() < STARTUP,
                "the SSR server did not come up on {ADDRESS} within {STARTUP:?}"
            );
            std::thread::sleep(Duration::from_millis(100));
        }
        server
    }
}

impl Drop for SsrServer {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn healthy() -> bool {
    let Ok(mut stream) = TcpStream::connect(ADDRESS) else {
        return false;
    };
    let mut reply = String::new();
    stream
        .write_all(b"GET /health HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
        .and_then(|()| stream.read_to_string(&mut reply))
        .is_ok_and(|_| reply.starts_with("HTTP/1.1 200"))
}

fn app() -> Application {
    app::testing::configure()
        .with_envs([("APP_URL", "http://portal.test"), ("INERTIA_SSR", "true")])
        .create()
}

// One test per server: tests run in parallel, and only one server fits on the gateway's port.
#[laravel::test(app = app)]
async fn server_rendered_pages_have_one_title_and_links_that_stay_on_site(app: Application) -> laravel::Result<()> {
    let _server = SsrServer::start();

    let html = app.get("/welcome").await.assert_ok().text();

    // Without SSR the head has no title at all, so one title also proves the page was rendered.
    assert_eq!(html.matches("<title").count(), 1, "{html}");
    // The page's own title, not the framework's `%s · {app name}` default.
    assert!(html.contains(">Willkommen bei Bitcoin Meetups</title>"), "{html}");
    assert!(html.contains(r#"<html lang="de">"#), "{html}");

    let spanish = app.get("/change_lang_country/es-ES").await;
    let html = app.get("/welcome").with_cookies_from(&spanish).await.assert_ok().text();
    assert!(html.contains(r#"<html lang="es">"#), "{html}");

    // A crafted country is the segment as typed; the navigation must not turn it into a link to
    // another host, as `/\host` and `//host` are.
    laravel::model::create!(app::models::Country::factory() { code: "\\evil.com" }).await?;
    let html = app.get("/%5Cevil.com/meetups").await.assert_ok().text();
    assert!(html.contains(r#"href="/%5Cevil.com/meetups""#), "{html}");
    for link in [r#"href="//"#, r#"href="/\"#] {
        assert!(!html.contains(link), "{link} in {html}");
    }

    // `MillLoginTest`: Google, Nostr and Lightning are three buttons; the Lightning code waits, hidden, behind the third.
    let html = app.get("/login").await.assert_ok().text();
    for label in ["Log in mit Google", "Log in mit Nostr", "Log in mit Lightning"] {
        assert!(html.contains(label), "{label} in {html}");
    }
    assert!(html.contains(r#"id="lightning-login" hidden="""#), "{html}");
    assert!(!html.contains("Lightning-Login anzeigen"), "{html}");

    // `SidebarNavigationEntriesTest`: a led meetup's entry shows the short name and carries the full one as its title.
    let leader = app::models::User::factory().create().await?;
    let meetup = laravel::model::create!(app::models::Meetup::factory() { name: "EINUNDZWANZIG WÜRZBURG" }).await?;
    meetup.leaders().attach(&leader).await?;
    let html = app
        .get("/%5Cevil.com/meetups")
        .acting_as(&leader)
        .await
        .assert_ok()
        .text();
    let at = html
        .find(r#"data-testid="sidebar-my-meetup""#)
        .expect("a led meetup entry");
    let start = html[..at].rfind("<a ").expect("the entry's link");
    let end = at + html[at..].find("</a>").expect("the entry's end");
    let entry = &html[start..end];
    assert!(entry.contains(r#"title="EINUNDZWANZIG WÜRZBURG""#), "{entry}");
    assert!(entry.contains(">WÜRZBURG</span>"), "{entry}");

    Ok(())
}
