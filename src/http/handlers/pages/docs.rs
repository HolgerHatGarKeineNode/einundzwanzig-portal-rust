//! `docs.websockets` and `docs.webhooks`: the values the developer docs read from this installation.

use laravel::config::Section;
use laravel::inertia::{self, Page};
use laravel::prelude::*;
use serde::Serialize;

use crate::config::services::{ChangeFeedConfig, RealtimeConfig};
use crate::http::handlers::changes;
use crate::http::pages::{Seo, Visit, seo};
use crate::http::url;

/// `ChangeRecorder::MAX_BROADCAST_BYTES`: Reverb's frame limit, above which an envelope is sent
/// with `truncated: true`.
const MAX_BROADCAST_BYTES: u32 = 10_000;
/// Shown while no Reverb app key is configured.
const KEY_PLACEHOLDER: &str = "{REVERB_APP_KEY}";

/// The fixed part of `einundzwanzig.webhooks`; only `require_approval` comes from the environment.
pub(crate) mod webhooks {
    pub const ALLOWED_RESOURCES: [&str; 2] = ["meetup", "meetup-event"];
    pub const TIMEOUT_SECONDS: u32 = 10;
    pub const BACKOFF_SECONDS: [u32; 5] = [60, 300, 1800, 7200, 21600];
    pub const AUTO_DISABLE_AFTER: u32 = 10;
    pub const CONTACT_NPUB: &str = "npub1pt0kw36ue3w2g4haxq3wgm6a2fhtptmzsjlc2j2vphtcgle72qesgpjyc6";
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DocsWebsockets {
    seo: Seo,
    connection: Connection,
    changes_url: String,
    max_broadcast_bytes: u32,
    prune_days: u32,
    resource_names: [&'static str; 6],
    api_reference_url: String,
    webhooks_url: String,
}

#[derive(Serialize)]
struct Connection {
    scheme: &'static str,
    host: String,
    port: u16,
    has_path: bool,
    ws_path: String,
    key: String,
    url: String,
    published: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DocsWebhooks {
    seo: Seo,
    subscriptions_url: String,
    changes_url: String,
    resources: [&'static str; 2],
    timeout_seconds: u32,
    auto_disable_after: u32,
    requires_approval: bool,
    prune_days: u32,
    backoff_seconds: [u32; 5],
    contact_npub: &'static str,
    api_reference_url: String,
    websockets_url: String,
}

pub async fn websockets(
    realtime: Section<RealtimeConfig>,
    feed: Section<ChangeFeedConfig>,
    request: Request,
) -> laravel::Result<Page> {
    let visit = Visit::of(&request).await?;

    Ok(inertia::render(
        "Docs/Websockets",
        DocsWebsockets {
            seo: Seo::new(&visit, seo::DOCS_WEBSOCKETS).await?,
            connection: connection(&realtime, request.host()),
            changes_url: url::to("api/changes"),
            max_broadcast_bytes: MAX_BROADCAST_BYTES,
            prune_days: feed.prune_days,
            resource_names: changes::RESOURCES,
            api_reference_url: url::to("docs/api"),
            webhooks_url: url::to("docs/webhooks"),
        },
    ))
}

pub async fn webhooks(feed: Section<ChangeFeedConfig>, request: Request) -> laravel::Result<Page> {
    let visit = Visit::of(&request).await?;

    Ok(inertia::render(
        "Docs/Webhooks",
        DocsWebhooks {
            seo: Seo::new(&visit, seo::DOCS_WEBHOOKS).await?,
            subscriptions_url: url::to("api/webhook-subscriptions"),
            changes_url: url::to("api/changes"),
            resources: webhooks::ALLOWED_RESOURCES,
            timeout_seconds: webhooks::TIMEOUT_SECONDS,
            auto_disable_after: webhooks::AUTO_DISABLE_AFTER,
            requires_approval: feed.webhooks_require_approval,
            prune_days: feed.prune_days,
            backoff_seconds: webhooks::BACKOFF_SECONDS,
            contact_npub: webhooks::CONTACT_NPUB,
            api_reference_url: url::to("docs/api"),
            websockets_url: url::to("docs/websockets"),
        },
    ))
}

/// The PHP page's `connection()`: where a browser opens the socket, from the public host when one
/// is configured, else from `APP_URL`.
fn connection(realtime: &RealtimeConfig, request_host: String) -> Connection {
    let config = laravel::config();
    let app_url = UrlParts::of(&config.app.url);
    let scheme = if app_url.scheme == "http" { "ws" } else { "wss" };
    let public_host = realtime.public_host.as_deref().map(trim_host).unwrap_or_default();
    let (host, port) = if public_host.is_empty() {
        let host = if app_url.host.is_empty() {
            request_host
        } else {
            app_url.host.to_owned()
        };
        (host, app_url.port.and_then(|port| port.parse().ok()))
    } else {
        match public_host.split_once(':') {
            Some((host, port)) => (host.to_owned(), port.parse().ok()),
            None => (public_host.to_owned(), None),
        }
    };
    let path = realtime.server_path.as_deref().unwrap_or_default().trim_matches('/');
    let ws_path = if path.is_empty() {
        String::new()
    } else {
        format!("/{path}")
    };
    let key = realtime.app_key.as_deref().map(crate::php::trim).unwrap_or_default();
    let shown_key = if key.is_empty() { KEY_PLACEHOLDER } else { key };

    Connection {
        url: format!(
            "{scheme}://{host}{}{ws_path}/app/{shown_key}",
            port.map(|port| format!(":{port}")).unwrap_or_default()
        ),
        port: port.unwrap_or(if scheme == "wss" { 443 } else { 80 }),
        has_path: !path.is_empty(),
        published: !key.is_empty(),
        key: shown_key.to_owned(),
        ws_path,
        scheme,
        host,
    }
}

/// The parts of `parse_url($url)` the page reads. The framework parses no URL strings outside a
/// request (its `host_of` is private to the hosts middleware).
struct UrlParts<'a> {
    scheme: &'a str,
    host: &'a str,
    port: Option<&'a str>,
}

impl<'a> UrlParts<'a> {
    fn of(url: &'a str) -> Self {
        let (scheme, rest) = url.split_once("://").unwrap_or(("", url));
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let authority = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
        let (host, port) = match authority.rsplit_once(':') {
            Some((host, port)) if port.bytes().all(|byte| byte.is_ascii_digit()) => (host, Some(port)),
            _ => (authority, None),
        };

        Self { scheme, host, port }
    }
}

/// `trim($host, " \t\n\r\0\x0B/")`.
fn trim_host(host: &str) -> &str {
    host.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B', '/'])
}
