//! The contract between the pages and the routes: every submit in `resources/js` (`form.<method>`,
//! `router.<method>`, `http.<method>`, `router.visit` with a `method`, `<Link method>` and `fetch`
//! with a `method`) is listed in `SUBMISSIONS` with a page that renders its URL, and the router
//! answers that URL with that method. A new submit fails the test until it is listed; a listed
//! URL whose route takes another method fails it as a `405` would in the browser.
//!
//! A page that picks its method from its state (create posts, edit puts) is listed per state by
//! hand; whether the page really sends that method in that state is beyond a static check and is
//! covered by the feature tests and the browser check.
//!
//! Run alone with `cargo test --test form_routes`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use app::models::{
    City, Country, Course, CourseEvent, Lecturer, Meetup, MeetupEvent, PersonalAccessToken, SelfHostedService, User,
    WebhookSubscription,
};
use laravel::Application;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use regex::Regex;
use serde_json::Value;

fn app() -> Application {
    app::testing::configure()
        .with_env(
            "CIPHERSWEET_KEY",
            "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
        )
        .create()
}

/// The first of `einundzwanzig.tag_editors`.
const EDITOR_NPUB: &str = "npub1pt0kw36ue3w2g4haxq3wgm6a2fhtptmzsjlc2j2vphtcgle72qesgpjyc6";

/// A submit as the frontend writes it, the page whose props carry its URL, and that URL with
/// `{prop.path}` placeholders. A `dynamic` method (`router.visit(url, { method })` with a
/// variable) names the method in front of each URL instead.
struct Submission {
    file: &'static str,
    method: &'static str,
    target: &'static str,
    page: &'static str,
    urls: &'static [&'static str],
}

const fn submit(
    file: &'static str,
    method: &'static str,
    target: &'static str,
    page: &'static str,
    urls: &'static [&'static str],
) -> Submission {
    Submission {
        file,
        method,
        target,
        page,
        urls,
    }
}

const SUBMISSIONS: &[Submission] = &[
    submit(
        "layouts/app-shell.tsx",
        "post",
        "/logout",
        "settings-profile",
        &["/logout"],
    ),
    submit(
        "layouts/app-shell.tsx",
        "delete",
        "dismissUrl",
        "settings-profile",
        &["{meetupPrivacyHint.dismissUrl}"],
    ),
    submit(
        "components/portal/tag-picker.tsx",
        "post",
        "createUrl",
        "meetup-event-edit",
        &["{tagPicker.createUrl}"],
    ),
    submit(
        "pages/Admin/Webhooks.tsx",
        "dynamic",
        "url",
        "admin-webhooks",
        &[
            "post {pending.0.approvalUrl}",
            "post {pending.0.rejectionUrl}",
            "delete {approved.0.approvalUrl}",
        ],
    ),
    submit(
        "pages/Auth/Login.tsx",
        "post",
        "nostrLoginUrl",
        "login",
        &["{nostrLoginUrl}"],
    ),
    submit(
        "pages/Auth/Login.tsx",
        "post",
        "checkErrorUrl",
        "login",
        &["{checkErrorUrl}"],
    ),
    submit(
        "pages/Auth/MobileLogin.tsx",
        "post",
        "confirmUrl",
        "mobile-login",
        &["{confirmUrl}"],
    ),
    submit(
        "pages/Auth/MobileLogin.tsx",
        "post",
        "switchAccountUrl",
        "mobile-login",
        &["{switchAccountUrl}"],
    ),
    submit(
        "pages/Cities/Form.tsx",
        "post",
        "urls.submit",
        "city-create",
        &["{urls.submit}"],
    ),
    submit(
        "pages/Cities/Form.tsx",
        "put",
        "urls.submit",
        "city-edit",
        &["{urls.submit}"],
    ),
    // The "Stadt hinzufügen" flyout picks a hit on the page that mounts it.
    submit(
        "components/portal/city-dialog.tsx",
        "post",
        "url",
        "course-event-edit",
        &["{urls.cities}"],
    ),
    submit(
        "components/portal/city-dialog.tsx",
        "post",
        "url",
        "meetup-edit",
        &["{urls.cities}"],
    ),
    submit(
        "pages/Courses/EventForm.tsx",
        "post",
        "urls.submit",
        "course-event-create",
        &["{urls.submit}"],
    ),
    submit(
        "pages/Courses/EventForm.tsx",
        "put",
        "urls.submit",
        "course-event-edit",
        &["{urls.submit}"],
    ),
    submit(
        "pages/Courses/EventForm.tsx",
        "delete",
        "urls.destroy",
        "course-event-edit",
        &["{urls.destroy}"],
    ),
    submit(
        "pages/Courses/Form.tsx",
        "post",
        "urls.submit",
        "course-create",
        &["{urls.submit}"],
    ),
    submit(
        "pages/Courses/Form.tsx",
        "put",
        "urls.submit",
        "course-edit",
        &["{urls.submit}"],
    ),
    submit(
        "pages/Dashboard.tsx",
        "post",
        "meetupsUrl",
        "dashboard",
        &["{meetupsUrl}"],
    ),
    submit(
        "pages/Dashboard.tsx",
        "delete",
        "removeUrl",
        "dashboard",
        &["{meetupsUrl}/1"],
    ),
    submit(
        "pages/Lecturers/Form.tsx",
        "post",
        "urls.submit",
        "lecturer-create",
        &["{urls.submit}"],
    ),
    submit(
        "pages/Lecturers/Form.tsx",
        "put",
        "urls.submit",
        "lecturer-edit",
        &["{urls.submit}"],
    ),
    submit(
        "pages/Meetups/Event.tsx",
        "post",
        "rsvpUrl",
        "meetup-event",
        &["{rsvpUrl}"],
    ),
    submit(
        "pages/Meetups/EventForm.tsx",
        "post",
        "urls.submit",
        "meetup-event-create",
        &["{urls.submit}"],
    ),
    submit(
        "pages/Meetups/EventForm.tsx",
        "put",
        "urls.submit",
        "meetup-event-edit",
        &["{urls.submit}"],
    ),
    submit(
        "pages/Meetups/EventForm.tsx",
        "post",
        "urls.cancellation",
        "meetup-event-edit",
        &["{urls.cancellation}"],
    ),
    submit(
        "pages/Meetups/EventForm.tsx",
        "delete",
        "urls.cancellation",
        "meetup-event-edit",
        &["{urls.cancellation}"],
    ),
    submit(
        "pages/Meetups/EventForm.tsx",
        "delete",
        "urls.destroy",
        "meetup-event-edit",
        &["{urls.destroy}"],
    ),
    submit(
        "pages/Meetups/Form.tsx",
        "post",
        "urls.submit",
        "meetup-create",
        &["{urls.submit}"],
    ),
    submit(
        "pages/Meetups/Form.tsx",
        "put",
        "urls.submit",
        "meetup-edit",
        &["{urls.submit}"],
    ),
    submit(
        "pages/Meetups/Form.tsx",
        "post",
        "url",
        "meetup-edit",
        &["{urls.leaders}"],
    ),
    submit(
        "pages/Meetups/Form.tsx",
        "delete",
        "`${url}/${leader.id}`",
        "meetup-edit",
        &["{urls.leaders}/1"],
    ),
    submit(
        "pages/Meetups/Landingpage.tsx",
        "delete",
        "url",
        "meetup-landing",
        &["{events.0.delete_url}"],
    ),
    submit(
        "pages/Services/Form.tsx",
        "post",
        "urls.submit",
        "service-create",
        &["{urls.submit}"],
    ),
    submit(
        "pages/Services/Form.tsx",
        "put",
        "urls.submit",
        "service-edit",
        &["{urls.submit}"],
    ),
    submit(
        "pages/Services/Landingpage.tsx",
        "delete",
        "url",
        "service-landing",
        &["{deleteUrl}"],
    ),
    submit(
        "pages/Settings/ApiTokens.tsx",
        "post",
        "storeUrl",
        "settings-api-tokens",
        &["{storeUrl}"],
    ),
    submit(
        "pages/Settings/ApiTokens.tsx",
        "delete",
        "token.destroy_url",
        "settings-api-tokens",
        &["{tokens.0.destroy_url}"],
    ),
    submit(
        "pages/Settings/LinkIdentity.tsx",
        "post",
        "proofUrl",
        "settings-link-identity",
        &["{proofUrl}"],
    ),
    submit(
        "pages/Settings/LinkIdentity.tsx",
        "delete",
        "proofUrl",
        "settings-link-identity",
        &["{proofUrl}"],
    ),
    submit(
        "pages/Settings/LinkIdentity.tsx",
        "post",
        "confirmUrl",
        "settings-link-identity",
        &["{confirmUrl}"],
    ),
    submit(
        "pages/Settings/Profile.tsx",
        "put",
        "updateUrl",
        "settings-profile",
        &["{updateUrl}"],
    ),
    // The timezone chooser on the profile page, and in the sidebar under the URL's country.
    submit(
        "components/portal/timezone-chooser.tsx",
        "put",
        "url",
        "settings-profile",
        &["{timezoneUrl}"],
    ),
    submit(
        "components/portal/timezone-chooser.tsx",
        "put",
        "url",
        "settings-profile",
        &["/de/settings/timezone"],
    ),
    submit(
        "pages/Settings/Profile.tsx",
        "delete",
        "url",
        "settings-profile",
        &["{updateUrl}"],
    ),
    submit(
        "pages/Settings/Webhooks.tsx",
        "post",
        "storeUrl",
        "settings-webhooks",
        &["{storeUrl}"],
    ),
    submit(
        "pages/Settings/Webhooks.tsx",
        "put",
        "subscription.activityUrl",
        "settings-webhooks",
        &["{subscriptions.0.activityUrl}"],
    ),
    submit(
        "pages/Settings/Webhooks.tsx",
        "put",
        "subscription.updateUrl",
        "settings-webhooks",
        &["{subscriptions.0.updateUrl}"],
    ),
    submit(
        "pages/Settings/Webhooks.tsx",
        "delete",
        "subscription.updateUrl",
        "settings-webhooks",
        &["{subscriptions.0.updateUrl}"],
    ),
    submit(
        "pages/Tags/Moderation.tsx",
        "post",
        "`${baseUrl}/${tag.id}/approval`",
        "tag-moderation",
        &["{baseUrl}/1/approval"],
    ),
    submit(
        "pages/Tags/Moderation.tsx",
        "delete",
        "`${baseUrl}/${tag.id}`",
        "tag-moderation",
        &["{baseUrl}/1"],
    ),
    submit(
        "pages/Tags/Moderation.tsx",
        "put",
        "`${baseUrl}/${tag.id}/position`",
        "tag-moderation",
        &["{baseUrl}/1/position"],
    ),
    submit(
        "pages/Tags/Moderation.tsx",
        "put",
        "`${baseUrl}/${tag.id}/featured`",
        "tag-moderation",
        &["{baseUrl}/1/featured"],
    ),
    submit(
        "pages/Tags/Moderation.tsx",
        "put",
        "url",
        "tag-moderation",
        &["{baseUrl}/1"],
    ),
];

#[test]
fn every_submit_in_the_frontend_is_listed() {
    let found = frontend_submissions();
    let listed: BTreeSet<(String, String, String)> = SUBMISSIONS
        .iter()
        .map(|submission| {
            (
                submission.file.to_owned(),
                submission.method.to_owned(),
                submission.target.to_owned(),
            )
        })
        .collect();

    let unlisted: Vec<_> = found.difference(&listed).collect();
    let stale: Vec<_> = listed.difference(&found).collect();
    assert!(
        unlisted.is_empty() && stale.is_empty(),
        "submits missing from SUBMISSIONS: {unlisted:#?}\nSUBMISSIONS the frontend no longer makes: {stale:#?}"
    );
}

/// `SpoofMethods` reads `_method` from form bodies only; Inertia sends JSON, so the field is
/// silently ignored and the request stays a `POST`. A hidden field of a native `<form method="post">`
/// is the exception: the browser posts it form-encoded (the OAuth consent page, whose answer
/// redirects to another origin).
#[test]
fn no_page_spoofs_its_method() {
    let spoofing: Vec<String> = sources()
        .into_iter()
        .filter(|(_, source)| {
            let native_form = source.contains(r#"<form method="post""#);
            source
                .lines()
                .filter(|line| line.contains("_method"))
                .any(|line| !(native_form && line.trim().starts_with(r#"<input type="hidden" name="_method""#)))
        })
        .map(|(file, _)| file)
        .collect();

    assert!(
        spoofing.is_empty(),
        "send the real method instead of `_method`: {spoofing:?}"
    );
}

#[laravel::test(app = app)]
async fn every_listed_submit_reaches_a_route_with_its_method(app: Application) -> laravel::Result<()> {
    let pages = render_pages(&app).await?;
    let routes = route_patterns(&app);

    let mut failures = Vec::new();
    for submission in SUBMISSIONS {
        let props = &pages[submission.page];
        for url in submission.urls {
            let (method, template) = match submission.method {
                "dynamic" => url.split_once(' ').expect("a dynamic submit names its method"),
                method => (method, *url),
            };
            let Some(url) = fill(template, props) else {
                failures.push(format!(
                    "{}: page `{}` has no props for `{template}`",
                    submission.file, submission.page
                ));
                continue;
            };
            let path = path_of(&url);
            let answering = methods_for(&routes, &path);
            if !answers(&answering, method) {
                failures.push(format!(
                    "{}: {} {path} ({}) — the route takes {answering:?}",
                    submission.file,
                    method.to_uppercase(),
                    submission.target
                ));
            }
        }
    }

    assert!(failures.is_empty(), "submits without a route:\n{}", failures.join("\n"));

    Ok(())
}

/// The check itself is sharp: a wrong method or an unknown URL is refused, also where only the
/// 404 fallback would have matched.
#[laravel::test(app = app)]
async fn a_wrong_method_or_url_finds_no_route(app: Application) -> laravel::Result<()> {
    let routes = route_patterns(&app);

    assert!(answers(&methods_for(&routes, "/logout"), "post"));
    assert!(!answers(&methods_for(&routes, "/logout"), "get"));
    assert!(!answers(&methods_for(&routes, "/no-such-page"), "post"));
    assert!(!answers(&methods_for(&routes, "/api/no-such-endpoint"), "post"));

    Ok(())
}

/// Every `(file, method, target)` the frontend submits to, the file relative to `resources/js`.
fn frontend_submissions() -> BTreeSet<(String, String, String)> {
    let target = r#"(`[^`]*`|"[^"]*"|'[^']*'|[A-Za-z_$][\w$]*(?:\??\.[A-Za-z_$][\w$]*)*)!?"#;
    let calls = Regex::new(&format!(
        r"\b(?:form|router|http)\s*\.\s*(post|put|patch|delete)\s*\(\s*{target}"
    ))
    .unwrap();
    let options = Regex::new(&format!(
        r"\b(?:router\s*\.\s*visit|fetch)\s*\(\s*{target}\s*,\s*\{{([^}}]*)\}}"
    ))
    .unwrap();
    let method_option = Regex::new(r#"\bmethod\s*(?::\s*['"](\w+)['"])?\s*[,}]"#).unwrap();
    let links = Regex::new(r"<Link\b[^>]*>").unwrap();
    let link_method = Regex::new(r#"\bmethod=["'](\w+)["']"#).unwrap();
    let link_href = Regex::new(r#"\bhref=(?:["']([^"']+)["']|\{([^}]+)\})"#).unwrap();

    let mut found = BTreeSet::new();
    for (file, source) in sources() {
        for call in calls.captures_iter(&source) {
            found.insert((file.clone(), call[1].to_owned(), unquoted(&call[2])));
        }
        for call in options.captures_iter(&source) {
            let body = format!("{},", &call[2]);
            let Some(method) = method_option.captures(&body) else {
                continue;
            };
            let method = method
                .get(1)
                .map_or("dynamic".to_owned(), |method| method.as_str().to_lowercase());
            if method != "get" {
                found.insert((file.clone(), method, unquoted(&call[1])));
            }
        }
        for link in links.find_iter(&source) {
            let (Some(method), Some(href)) = (link_method.captures(link.as_str()), link_href.captures(link.as_str()))
            else {
                continue;
            };
            let href = href.get(1).or(href.get(2)).unwrap().as_str();
            if &method[1] != "get" {
                found.insert((file.clone(), method[1].to_lowercase(), href.to_owned()));
            }
        }
    }

    found
}

fn unquoted(target: &str) -> String {
    target.trim_matches(|quote| quote == '"' || quote == '\'').to_owned()
}

/// The `.ts` and `.tsx` files under `resources/js`, without the design showcase's dev fixtures.
fn sources() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/js");
    let mut files = Vec::new();
    collect(&root, &root, &mut files);
    files
}

fn collect(root: &Path, directory: &Path, files: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        let relative = path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
        if path.is_dir() {
            if relative != "dev" {
                collect(root, &path, files);
            }
        } else if relative.ends_with(".ts") || relative.ends_with(".tsx") {
            files.push((relative, std::fs::read_to_string(&path).unwrap()));
        }
    }
}

/// The template with each `{prop.path}` replaced by that string prop.
fn fill(template: &str, props: &Value) -> Option<String> {
    let placeholder = Regex::new(r"\{([\w.]+)\}").unwrap();
    let mut url = template.to_owned();
    for capture in placeholder.captures_iter(template) {
        let pointer = format!("/{}", capture[1].replace('.', "/"));
        let value = props.pointer(&pointer)?.as_str()?;
        url = url.replace(&capture[0], value);
    }

    Some(url)
}

fn path_of(url: &str) -> String {
    let without_origin = url
        .split_once("://")
        .map_or(url, |(_, rest)| rest.find('/').map_or("/", |slash| &rest[slash..]));

    without_origin.split(['?', '#']).next().unwrap_or_default().to_owned()
}

/// The methods of every route whose pattern matches `path`.
fn methods_for<'a>(routes: &'a [(Regex, Vec<String>)], path: &str) -> Vec<&'a str> {
    routes
        .iter()
        .filter(|(pattern, _)| pattern.is_match(path))
        .flat_map(|(_, methods)| methods.iter().map(String::as_str))
        .collect()
}

fn answers(methods: &[&str], method: &str) -> bool {
    methods
        .iter()
        .any(|candidate| candidate.eq_ignore_ascii_case(method) || *candidate == "ANY")
}

/// Each route's URI as an anchored pattern, with its methods. The 404 fallbacks match any
/// single segment with any method, so they would answer every renamed URL and are left out.
fn route_patterns(app: &Application) -> Vec<(Regex, Vec<String>)> {
    let parameter = Regex::new(r"\{(\*)?[^}]+\}").unwrap();

    app.routes()
        .iter()
        .filter(|route| !route.uri.contains("{fallback}"))
        .map(|route| {
            let uri = format!("/{}", route.uri.trim_start_matches('/'));
            let mut pattern = String::from("^");
            let mut last = 0;
            for capture in parameter.captures_iter(&uri) {
                let whole = capture.get(0).unwrap();
                pattern.push_str(&regex::escape(&uri[last..whole.start()]));
                pattern.push_str(if capture.get(1).is_some() { ".+" } else { "[^/]+" });
                last = whole.end();
            }
            pattern.push_str(&regex::escape(&uri[last..]));
            pattern.push('$');

            (Regex::new(&pattern).unwrap(), route.methods.clone())
        })
        .collect()
}

/// The props of every page `SUBMISSIONS` names, rendered for a user who may use all of it.
async fn render_pages(app: &Application) -> laravel::Result<BTreeMap<&'static str, Value>> {
    let germany = create!(Country::factory() { code: "de", name: "Deutschland" }).await?;
    let owner = create!(User::factory() { timezone: "Europe/Berlin", nostr: EDITOR_NPUB }).await?;
    let board = create!(User::factory() { nostr: app::board::MEMBERS[3] }).await?;
    let lightning = User::create_for_login("lightning@example.com", Some(&"1".repeat(64)), None).await?;

    let city = create!(City::factory() { country: &germany, created_by: owner.id }).await?;
    let meetup =
        create!(Meetup::factory() { city: &city, slug: "franken", created_by: owner.id, rsvp_enabled: true }).await?;
    meetup.add_creator_as_leader().await?;
    let meetup_event = create!(MeetupEvent::factory() { meetup: &meetup }).await?;
    let lecturer = create!(Lecturer::factory() { created_by: owner.id }).await?;
    let course = create!(Course::factory() { created_by: owner.id }).await?;
    let course_event = create!(CourseEvent::factory() { course: &course, city: &city, created_by: owner.id }).await?;
    let service = create!(SelfHostedService::factory() { created_by: owner.id }).await?;
    create!(PersonalAccessToken::factory() { tokenable: &owner }).await?;
    create!(WebhookSubscription::factory() { user_id: owner.id }).await?;
    create!(WebhookSubscription::factory() { approved_at: None }).await?;
    create!(WebhookSubscription::factory() { approved_at: Some(laravel::now()) }).await?;

    let as_owner = [
        ("meetup-create", "/de/meetup-create".to_owned()),
        ("meetup-edit", format!("/de/meetup-edit/{}", meetup.id)),
        ("meetup-landing", "/de/meetup/franken".to_owned()),
        ("meetup-event", format!("/de/meetup/franken/event/{}", meetup_event.id)),
        ("meetup-event-create", format!("/de/meetup/{}/events/create", meetup.id)),
        (
            "meetup-event-edit",
            format!("/de/meetup/{}/events/{}/edit", meetup.id, meetup_event.id),
        ),
        ("lecturer-create", "/de/lecturer-create".to_owned()),
        ("lecturer-edit", format!("/de/lecturer-edit/{}", lecturer.id)),
        ("course-create", "/de/course-create".to_owned()),
        ("course-edit", format!("/de/course-edit/{}", course.id)),
        ("course-event-create", format!("/de/course/{}/events/create", course.id)),
        (
            "course-event-edit",
            format!("/de/course/{}/events/{}/edit", course.id, course_event.id),
        ),
        ("city-create", "/de/city-create".to_owned()),
        ("city-edit", format!("/de/city-edit/{}", city.id)),
        ("service-create", "/de/service-create".to_owned()),
        ("service-edit", format!("/de/service-edit/{}", service.id)),
        ("service-landing", format!("/de/service/{}", service.slug)),
        ("dashboard", "/de/dashboard".to_owned()),
        ("settings-profile", "/de/settings/profile".to_owned()),
        ("settings-api-tokens", "/de/settings/api-tokens".to_owned()),
        ("settings-webhooks", "/de/settings/webhooks".to_owned()),
        ("tag-moderation", "/de/tags/moderation".to_owned()),
        ("mobile-login", "/auth/mobile?device_name=Pixel".to_owned()),
    ];

    let mut pages = BTreeMap::new();
    for (page, path) in as_owner {
        pages.insert(page, props_of(app.get(&path).acting_as(&owner).await));
    }
    pages.insert(
        "settings-link-identity",
        props_of(app.get("/de/settings/link-identity").acting_as(&lightning).await),
    );
    pages.insert(
        "admin-webhooks",
        props_of(app.get("/de/admin/webhooks").acting_as(&board).await),
    );
    pages.insert("login", props_of(app.get("/login").await));

    Ok(pages)
}

fn props_of(response: TestResponse) -> Value {
    Value::Object(response.assert_inertia().page().props.clone())
}
