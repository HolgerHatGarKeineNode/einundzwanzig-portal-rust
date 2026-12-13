//! The OAuth server MCP clients sign in through: discovery, client registration, the consent
//! page, the authorization code grant with PKCE, refresh, and Passport's transient cookie token.

use app::models::{PassportClient, PassportRefreshToken, User};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;
use sha2::{Digest, Sha256};

const REDIRECT_URI: &str = "http://localhost:6274/oauth/callback";
const VERIFIER: &str = "a-pkce-verifier-of-enough-length-0123456789-abcdefghijklmnop";
const MCP_ACCEPT: &str = "application/json, text/event-stream";

#[derive(serde::Deserialize)]
struct Keys {
    private_key: String,
    public_key: String,
}

fn app_with_keys() -> Application {
    let keys: Keys = serde_json::from_str(include_str!("fixtures/oauth_test_keys.json")).unwrap();
    app::testing::configure()
        .with_env("PASSPORT_PRIVATE_KEY", keys.private_key)
        .with_env("PASSPORT_PUBLIC_KEY", keys.public_key)
        .create()
}

/// The signing keys plus a throwaway key for the encrypted user columns.
fn app_with_keys_and_ciphersweet() -> Application {
    let keys: Keys = serde_json::from_str(include_str!("fixtures/oauth_test_keys.json")).unwrap();
    app::testing::configure()
        .with_env("PASSPORT_PRIVATE_KEY", keys.private_key)
        .with_env("PASSPORT_PUBLIC_KEY", keys.public_key)
        .with_env(
            "CIPHERSWEET_KEY",
            "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
        )
        .create()
}

fn app_url(path: &str) -> String {
    format!("{}/{path}", laravel::config().app.url.trim_end_matches('/'))
}

fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

fn authorize_path(client_id: &str, method: &str) -> String {
    let challenge = if method == "S256" {
        challenge(VERIFIER)
    } else {
        VERIFIER.to_owned()
    };
    format!(
        "/oauth/authorize?client_id={client_id}&redirect_uri={REDIRECT_URI}&response_type=code&scope=mcp:use\
         &state=xyz&code_challenge={challenge}&code_challenge_method={method}"
    )
}

/// The value of `name` in the query of a redirect target.
fn query_value(location: &str, name: &str) -> Option<String> {
    let (_, query) = location.split_once('?')?;
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value.to_owned())
}

async fn register(app: &Application) -> String {
    let registered = app
        .post("/oauth/register")
        .json(json!({"client_name": "Test Client", "redirect_uris": [REDIRECT_URI]}))
        .await;
    registered.assert_status(201);
    registered.json()["client_id"].as_str().unwrap().to_owned()
}

/// The consent page for a fresh client, approved: the redirect to the client with its code.
async fn approved_code(app: &Application, user: &User, client_id: &str) -> String {
    let consent = app.get(authorize_path(client_id, "S256")).acting_as(user).await;
    let page = consent.assert_ok().assert_inertia();
    page.component("Auth/OAuthAuthorize");
    let auth_token = page.prop("authToken").and_then(Value::as_str).unwrap().to_owned();

    let approved = app
        .post("/oauth/authorize")
        .acting_as(user)
        .with_cookies_from(&consent)
        .form([
            ("auth_token", auth_token.as_str()),
            ("state", "xyz"),
            ("client_id", client_id),
        ])
        .await;
    approved.assert_redirect();
    let location = approved.header("location").unwrap().to_owned();
    assert!(location.starts_with(REDIRECT_URI), "{location}");
    assert_eq!(query_value(&location, "state").as_deref(), Some("xyz"));

    query_value(&location, "code").expect("the redirect carries a code")
}

async fn exchange(app: &Application, form: &[(&str, &str)]) -> TestResponse {
    app.post("/oauth/token").form(form).await
}

async fn tools_list(app: &Application, bearer: &str) -> TestResponse {
    app.post("/mcp")
        .token(bearer)
        .header("accept", MCP_ACCEPT)
        .json(json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}))
        .await
}

#[laravel::test]
async fn the_metadata_points_clients_at_the_endpoints(app: Application) -> laravel::Result<()> {
    app.get("/.well-known/oauth-protected-resource/mcp")
        .await
        .assert_ok()
        .assert_header("cache-control", "no-cache, private")
        .assert_exact_json(json!({
            "resource": app_url("mcp"),
            "authorization_servers": [laravel::config().app.url.trim_end_matches('/')],
            "scopes_supported": ["mcp:use"],
        }));
    app.get("/.well-known/oauth-authorization-server")
        .await
        .assert_ok()
        .assert_json(json!({
            "authorization_endpoint": app_url("oauth/authorize"),
            "token_endpoint": app_url("oauth/token"),
            "registration_endpoint": app_url("oauth/register"),
            "code_challenge_methods_supported": ["S256"],
            "grant_types_supported": ["authorization_code", "refresh_token"],
            "token_endpoint_auth_methods_supported": ["none", "client_secret_basic", "client_secret_post"],
        }));

    Ok(())
}

#[laravel::test]
async fn clients_register_only_permitted_redirect_uris(app: Application) -> laravel::Result<()> {
    let client_id = register(&app).await;
    let client = PassportClient::query().first().await?.unwrap();
    assert_eq!(client.id.to_string(), client_id);
    assert_eq!(client.redirect_uri_list(), [REDIRECT_URI]);

    // A loopback name in the user info is not a loopback host (security fix F1).
    for refused in [
        "https://claude.ai.evil.example/cb",
        "http://localhost:x@evil.example/cb",
        "http://localhost@evil.example/cb",
        "http://127.0.0.1:80@evil.example/cb",
        "http://[::1]:1@evil.example/cb",
        "http://localhost:99999/cb",
    ] {
        app.post("/oauth/register")
            .json(json!({"redirect_uris": [refused]}))
            .await
            .assert_status(400)
            .assert_json(json!({"error": "invalid_redirect_uri"}));
    }
    assert_eq!(PassportClient::query().count().await?, 1);

    for accepted in [
        "https://claude.ai/api/mcp/auth_callback",
        "https://claude.com/api/mcp/auth_callback",
        "http://localhost/callback",
        "http://127.0.0.1:6274/oauth/callback",
        "http://[::1]:33418/callback",
    ] {
        app.post("/oauth/register")
            .json(json!({"redirect_uris": [accepted]}))
            .await
            .assert_status(201);
    }
    assert_eq!(PassportClient::query().count().await?, 6);

    Ok(())
}

#[laravel::test(app = app_with_keys)]
async fn an_approved_client_calls_mcp_and_refreshes_its_token(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let client_id = register(&app).await;
    let code = approved_code(&app, &user, &client_id).await;

    // The verifier must match the challenge.
    exchange(
        &app,
        &[
            ("grant_type", "authorization_code"),
            ("client_id", &client_id),
            ("redirect_uri", REDIRECT_URI),
            (
                "code_verifier",
                "another-verifier-of-enough-length-0123456789-abcdefghij",
            ),
            ("code", &code),
        ],
    )
    .await
    .assert_status(400)
    .assert_json(json!({"error": "invalid_grant"}));

    let code = approved_code(&app, &user, &client_id).await;
    let issued = exchange(
        &app,
        &[
            ("grant_type", "authorization_code"),
            ("client_id", &client_id),
            ("redirect_uri", REDIRECT_URI),
            ("code_verifier", VERIFIER),
            ("code", &code),
        ],
    )
    .await;
    issued.assert_ok().assert_json(json!({"token_type": "Bearer"}));
    let tokens = issued.json();
    let access = tokens["access_token"].as_str().unwrap().to_owned();
    let refresh = tokens["refresh_token"].as_str().unwrap().to_owned();

    // A code is redeemed once.
    exchange(
        &app,
        &[
            ("grant_type", "authorization_code"),
            ("client_id", &client_id),
            ("redirect_uri", REDIRECT_URI),
            ("code_verifier", VERIFIER),
            ("code", &code),
        ],
    )
    .await
    .assert_status(400);

    let listed = tools_list(&app, &access).await;
    listed.assert_ok();
    assert_eq!(listed.json()["result"]["tools"].as_array().unwrap().len(), 28);

    let refreshed = exchange(
        &app,
        &[
            ("grant_type", "refresh_token"),
            ("client_id", &client_id),
            ("refresh_token", &refresh),
        ],
    )
    .await;
    refreshed.assert_ok();
    let renewed = refreshed.json()["access_token"].as_str().unwrap().to_owned();

    tools_list(&app, &renewed).await.assert_ok();
    // Symfony's default reaches the guard's refusal too.
    tools_list(&app, &access)
        .await
        .assert_status(401)
        .assert_header("cache-control", "no-cache, private");

    Ok(())
}

#[laravel::test(app = app_with_keys)]
async fn a_client_the_user_approved_before_skips_the_consent_page(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let client_id = register(&app).await;
    let code = approved_code(&app, &user, &client_id).await;
    exchange(
        &app,
        &[
            ("grant_type", "authorization_code"),
            ("client_id", &client_id),
            ("redirect_uri", REDIRECT_URI),
            ("code_verifier", VERIFIER),
            ("code", &code),
        ],
    )
    .await
    .assert_ok();

    let again = app.get(authorize_path(&client_id, "S256")).acting_as(&user).await;
    again.assert_redirect();
    assert!(query_value(again.header("location").unwrap(), "code").is_some());

    Ok(())
}

#[laravel::test]
async fn a_denied_request_returns_the_error_to_the_client(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let client_id = register(&app).await;
    let consent = app.get(authorize_path(&client_id, "S256")).acting_as(&user).await;
    let auth_token = consent
        .assert_inertia()
        .prop("authToken")
        .and_then(Value::as_str)
        .unwrap()
        .to_owned();

    // Another auth token is refused, and the pending request is gone with it.
    app.delete("/oauth/authorize")
        .acting_as(&user)
        .with_cookies_from(&consent)
        .form([("auth_token", "not-the-token"), ("client_id", client_id.as_str())])
        .await
        .assert_status(403);

    let consent = app.get(authorize_path(&client_id, "S256")).acting_as(&user).await;
    let auth_token_again = consent
        .assert_inertia()
        .prop("authToken")
        .and_then(Value::as_str)
        .unwrap()
        .to_owned();
    assert_ne!(auth_token, auth_token_again);
    let denied = app
        .delete("/oauth/authorize")
        .acting_as(&user)
        .with_cookies_from(&consent)
        .form([
            ("auth_token", auth_token_again.as_str()),
            ("state", "xyz"),
            ("client_id", client_id.as_str()),
        ])
        .await;
    denied.assert_redirect();
    let location = denied.header("location").unwrap();
    assert_eq!(query_value(location, "error").as_deref(), Some("access_denied"));
    assert_eq!(query_value(location, "code"), None);

    Ok(())
}

#[laravel::test]
async fn authorization_requires_pkce_with_s256_and_a_registered_redirect(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let client_id = register(&app).await;

    let plain = app.get(authorize_path(&client_id, "plain")).acting_as(&user).await;
    plain.assert_status(400);
    let without = app
        .get(format!(
            "/oauth/authorize?client_id={client_id}&redirect_uri={REDIRECT_URI}&response_type=code&scope=mcp:use"
        ))
        .acting_as(&user)
        .await;
    assert!(
        without
            .header("location")
            .is_none_or(|location| query_value(location, "code").is_none())
    );
    assert_ne!(without.status().as_u16(), 200);

    let foreign = authorize_path(&client_id, "S256").replace(REDIRECT_URI, "http://localhost:9999/elsewhere");
    let refused = app.get(foreign).acting_as(&user).await;
    assert!(
        refused.header("location").is_none(),
        "a foreign redirect URI must not be followed"
    );

    // A guest is sent to the login first.
    app.get(authorize_path(&client_id, "S256")).await.assert_redirect();

    Ok(())
}

#[laravel::test]
async fn the_transient_cookie_signs_the_browser_in_to_mcp_with_its_csrf_token(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let refreshed = app
        .post("/oauth/token/refresh")
        .acting_as(&user)
        .with_session(json!({"_token": "the-session-csrf-token"}))
        .await;
    refreshed.assert_ok().assert_see("Refreshed.");
    let jwt = refreshed.cookie("laravel_token").expect("the transient token cookie");
    let claims: Value = serde_json::from_slice(
        &URL_SAFE_NO_PAD
            .decode(jwt.split('.').nth(1).unwrap())
            .or_else(|_| STANDARD.decode(jwt.split('.').nth(1).unwrap()))
            .unwrap(),
    )?;
    assert_eq!(claims["sub"], json!(user.id));
    assert_eq!(claims["csrf"], "the-session-csrf-token");

    let call = |csrf: Option<&'static str>| {
        let mut request = app
            .post("/mcp")
            .with_cookies_from(&refreshed)
            .header("accept", MCP_ACCEPT)
            .json(json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
        if let Some(csrf) = csrf {
            request = request.header("x-csrf-token", csrf);
        }
        request
    };
    call(Some("the-session-csrf-token")).await.assert_ok();
    call(None).await.assert_status(401);
    call(Some("another-token")).await.assert_status(401);

    // Without a session the route sends the guest to the login.
    app.post("/oauth/token/refresh").await.assert_redirect();

    Ok(())
}

/// The web group's CSRF check answers before any route middleware (laravel-rust 0.3.0: `403` with
/// `TokenMismatch`); the response still carries Symfony's default `Cache-Control`, as every response
/// of the PHP app does.
#[laravel::test]
async fn a_forged_refresh_is_refused_with_the_default_cache_control(app: Application) {
    app.post("/oauth/token/refresh")
        .header("sec-fetch-site", "cross-site")
        .await
        .assert_status(403)
        .assert_header("x-csrf-error", "token-mismatch")
        .assert_header("cache-control", "no-cache, private");
}

/// The email column is CipherSweet ciphertext; the page shows what the user signed in with.
#[laravel::test(app = app_with_keys_and_ciphersweet)]
async fn the_consent_page_names_the_client_and_the_plaintext_email(app: Application) -> laravel::Result<()> {
    let user = User::create_for_login("satoshi@example.org", None, None).await?;
    assert_ne!(user.email.as_deref(), Some("satoshi@example.org"));
    let client_id = register(&app).await;

    let consent = app.get(authorize_path(&client_id, "S256")).acting_as(&user).await;
    let page = consent.assert_ok().assert_inertia();
    page.component("Auth/OAuthAuthorize");
    assert_eq!(page.prop("userEmail"), Some(&json!("satoshi@example.org")));
    assert_eq!(page.prop("client.name"), Some(&json!("Test Client")));

    Ok(())
}

/// A freshly issued (access, refresh) pair for a new client the user approved.
async fn issued_tokens(app: &Application, user: &User) -> (String, String, String) {
    let client_id = register(app).await;
    let code = approved_code(app, user, &client_id).await;
    let issued = exchange(
        app,
        &[
            ("grant_type", "authorization_code"),
            ("client_id", &client_id),
            ("redirect_uri", REDIRECT_URI),
            ("code_verifier", VERIFIER),
            ("code", &code),
        ],
    )
    .await;
    issued.assert_ok();
    let tokens = issued.json();

    (
        client_id,
        tokens["access_token"].as_str().unwrap().to_owned(),
        tokens["refresh_token"].as_str().unwrap().to_owned(),
    )
}

async fn refresh(app: &Application, client_id: &str, refresh_token: &str) -> TestResponse {
    exchange(
        app,
        &[
            ("grant_type", "refresh_token"),
            ("client_id", client_id),
            ("refresh_token", refresh_token),
        ],
    )
    .await
}

#[laravel::test(app = app_with_keys)]
async fn a_used_or_revoked_refresh_token_is_refused(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let revoked = json!({"error": "invalid_grant", "hint": "Token has been revoked"});

    // Refreshing revokes the token it used, so a replay fails.
    let (client_id, _, refresh_token) = issued_tokens(&app, &user).await;
    refresh(&app, &client_id, &refresh_token).await.assert_ok();
    refresh(&app, &client_id, &refresh_token)
        .await
        .assert_status(400)
        .assert_json(revoked.clone());

    // So does one revoked in the database before its first use.
    let (client_id, _, refresh_token) = issued_tokens(&app, &user).await;
    PassportRefreshToken::query()
        .filter(PassportRefreshToken::revoked.eq(false))
        .update()
        .revoked(true)
        .await?;
    refresh(&app, &client_id, &refresh_token)
        .await
        .assert_status(400)
        .assert_json(revoked);

    Ok(())
}

#[laravel::test(app = app_with_keys)]
async fn an_expired_refresh_token_is_refused(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (client_id, _, refresh_token) = issued_tokens(&app, &user).await;

    // Passport's refresh tokens live fourteen days.
    app.travel(15.days());
    refresh(&app, &client_id, &refresh_token)
        .await
        .assert_status(400)
        .assert_json(json!({"error": "invalid_grant", "hint": "Token has expired"}));

    Ok(())
}

/// The `X-Frame-Options` and every `Content-Security-Policy` a response carries.
fn framing(response: &TestResponse) -> (Option<&str>, Vec<&str>) {
    let policies = response
        .headers()
        .get_all("content-security-policy")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .collect();

    (response.header("x-frame-options"), policies)
}

/// laravel/mcp's `AddAuthorizationFramingHeaders`: every answer of the consent routes refuses
/// framing, the guest redirect and the CSRF refusal too; the token refresh and other pages keep
/// `SAMEORIGIN` without a policy.
#[laravel::test(app = app_with_keys)]
async fn the_consent_pages_refuse_to_be_framed(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let client_id = register(&app).await;
    let denied = (Some("DENY"), vec!["frame-ancestors 'none'"]);

    let consent = app.get(authorize_path(&client_id, "S256")).acting_as(&user).await;
    consent.assert_ok();
    assert_eq!(framing(&consent), denied, "the consent page");
    for (method, path) in [
        ("GET", authorize_path(&client_id, "S256")),
        ("GET", "/oauth/device".to_owned()),
        ("GET", "/oauth/device/authorize".to_owned()),
        ("POST", "/oauth/device/authorize".to_owned()),
        ("DELETE", "/oauth/device/authorize".to_owned()),
        ("POST", "/oauth/authorize".to_owned()),
        ("DELETE", "/oauth/authorize".to_owned()),
    ] {
        let guest = match method {
            "GET" => app.get(&path).await,
            "POST" => app.post(&path).await,
            _ => app.delete(&path).await,
        };
        assert_eq!(framing(&guest), denied, "{method} {path} as a guest");
    }
    let forged = app
        .post("/oauth/authorize")
        .acting_as(&user)
        .header("sec-fetch-site", "cross-site")
        .await;
    forged
        .assert_status(403)
        .assert_header("x-csrf-error", "token-mismatch");
    assert_eq!(framing(&forged), denied, "the CSRF refusal");

    let same_origin = (Some("SAMEORIGIN"), Vec::<&str>::new());
    let refresh = app.post("/oauth/token/refresh").acting_as(&user).await;
    assert_eq!(framing(&refresh), same_origin, "the token refresh");
    let welcome = app.get("/welcome").await;
    assert_eq!(framing(&welcome), same_origin, "another page");

    Ok(())
}

/// The PHP app's `RejectedBearerTokenIsNotReportedTest`: a client with a stale or foreign token is
/// refused with a 401, and the refusal is no error to report.
#[laravel::test(app = app_with_keys)]
async fn an_invalid_bearer_token_on_mcp_is_refused_without_a_report(app: Application) -> laravel::Result<()> {
    app.post("/mcp")
        .token("not-a-valid-access-token")
        .header("accept", MCP_ACCEPT)
        .json(json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}))
        .await
        .assert_unauthorized()
        .assert_nothing_reported();

    Ok(())
}
