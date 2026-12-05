use laravel::testing::prelude::*;

/// The files OLD's web server served from `public/` without a route; links, apps and crawlers
/// still ask for them.
#[laravel::test]
async fn the_public_files_of_the_php_app_are_served(app: Application) {
    for path in [
        "/robots.txt",
        "/site.webmanifest",
        "/favicon.ico",
        "/favicon.svg",
        "/favicon-16x16.png",
        "/favicon-32x32.png",
        "/apple-touch-icon.png",
        "/android-chrome-192x192.png",
        "/android-chrome-512x512.png",
        "/.well-known/assetlinks.json",
        "/img/social.jpg",
        // The default meetup, lecturer and course logo of the resources and the API.
        "/img/einundzwanzig.png",
        "/img/social/en.png",
        "/img/domains/de-DE.jpg",
        "/bitfest/",
        "/bitfest/index.html",
    ] {
        app.get(path).await.assert_ok();
    }
}

#[laravel::test]
async fn every_page_links_the_icons_and_the_manifest(app: Application) {
    let html = app.get("/welcome").await.assert_ok().text();

    for link in [
        r#"<link rel="apple-touch-icon" sizes="180x180" href="/apple-touch-icon.png">"#,
        r#"<link rel="icon" type="image/png" sizes="32x32" href="/favicon-32x32.png">"#,
        r#"<link rel="icon" type="image/png" sizes="16x16" href="/favicon-16x16.png">"#,
        r#"<link rel="manifest" href="/site.webmanifest">"#,
    ] {
        assert!(html.contains(link), "missing {link}");
    }
}

#[laravel::test]
async fn a_file_below_public_img_wins_over_the_image_route_only_there(app: Application) {
    app.get("/img/social.jpg")
        .await
        .assert_ok()
        .assert_header("content-type", "image/jpeg");

    // Only reads: OLD's web server never answered a write with the file.
    app.post("/img/social.jpg").await.assert_status(405);

    // `/img-public` only ever reads stored pictures, as the PHP route did.
    app.get("/img-public/social.jpg").await.assert_not_found();
}
