//! A NIP-01 relay client: publish one event, or read the events matching a filter until EOSE.
//! Every relay gets its own connection, all relays are asked at once, and each answer is bounded
//! by a timeout; the PHP app asked them one after another and waited up to a minute per frame.
//! rust-nostr frames the messages and checks the events; the connection is our own, because
//! nostr-sdk's pool merges the relays' answers and counts an `OK true` asking for auth as accepted.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use futures_util::future::join_all;
use futures_util::{SinkExt, StreamExt};
use nostr::event::Event;
use nostr::filter::Filter;
use nostr::message::{ClientMessage, MachineReadablePrefix, RelayMessage, SubscriptionId};
use rustls::ClientConfig;
use rustls::pki_types::ServerName;
use rustls_platform_verifier::BuilderVerifierExt;
use serde_json::Value;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;

use crate::php;

/// Relays cap a message at a few hundred kilobytes; nothing the portal reads comes close.
const MAX_MESSAGE_BYTES: usize = 1 << 20;

/// What one relay made of a published event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivery {
    pub relay: String,
    /// The `EVENT` frame went out.
    pub sent: bool,
    /// The relay answered `OK true` for this event.
    pub accepted: bool,
    /// The relay's message with its `OK true`, or why the event was not accepted.
    pub message: String,
}

/// Send the event to every relay; one `Delivery` per relay, in the given order.
pub async fn publish(event: &Event, relays: &[String], timeout: Duration) -> Vec<Delivery> {
    join_all(relays.iter().map(|relay| publish_to(relay, event, timeout))).await
}

/// Whether any relay accepted the event.
pub fn any_accepted(deliveries: &[Delivery]) -> bool {
    deliveries.iter().any(|delivery| delivery.accepted)
}

async fn publish_to(relay: &str, event: &Event, timeout: Duration) -> Delivery {
    let mut sent = false;
    let mut refusal = None;
    let outcome = tokio::time::timeout(timeout, async {
        let mut socket = connect(relay).await?;
        socket
            .send(Message::text(ClientMessage::Event(Cow::Borrowed(event)).as_json()))
            .await?;
        sent = true;
        let answer = await_ok(&mut socket, event, &mut refusal).await?;
        let _ = socket.close(None).await;
        Ok::<_, RelayError>(answer)
    })
    .await;

    let (accepted, message) = match outcome {
        Ok(Ok(Ok(message))) => (true, message),
        Ok(Ok(Err(reason))) => {
            tracing::warn!(relay, event = %event.id, reason, "Nostr relay refused the event");
            (false, reason)
        }
        Ok(Err(error)) => {
            tracing::warn!(relay, event = %event.id, %error, "Nostr relay dropped the event");
            (false, format!("transport: {error}"))
        }
        Err(_) => {
            tracing::warn!(relay, event = %event.id, "Nostr relay did not answer in time");
            let reason = refusal.unwrap_or_else(|| format!("transport: no answer within {} s", timeout.as_secs()));
            (false, reason)
        }
    };

    Delivery {
        relay: relay.to_owned(),
        sent,
        accepted,
        message,
    }
}

/// swentel's `Request::getResponseFromRelay`, which refuses an `OK true` saying the author is
/// restricted, with the PHP transmitter's `interpret` on top: only an `OK true` naming this event
/// accepts. An `OK true` asking for authentication refuses too; swentel would answer it with an
/// `AUTH` instead, a choice this app does not follow. Every other frame is a refusal
/// whose reason is the first such frame's, kept in `refusal` so a timeout still reports it; the
/// wait ends with this event's `OK`, a `CLOSED`, an `ERROR:` notice or the end of the stream.
async fn await_ok(
    socket: &mut Socket,
    event: &Event,
    refusal: &mut Option<String>,
) -> Result<Result<String, String>, RelayError> {
    while let Some(message) = socket.next().await {
        let (reason, last) = match relay_message(message?) {
            Some(RelayMessage::Ok {
                event_id,
                status,
                message,
            }) => {
                let gated = matches!(
                    MachineReadablePrefix::parse(&message),
                    Some(MachineReadablePrefix::AuthRequired | MachineReadablePrefix::Restricted)
                );
                match (event_id == event.id, status) {
                    (true, true) if !gated => return Ok(Ok(message.into_owned())),
                    // Divergence, kept on purpose: swentel ends the wait at the first `OK true` and
                    // throws on the first `OK false`, whatever their id, so the PHP app refuses on an
                    // `OK` for another event; this waits on for the `OK` naming ours.
                    (false, true) => (format!("OK for another event id: {event_id}"), false),
                    (ours, _) if message.is_empty() => ("OK false without a message".to_owned(), ours),
                    (ours, _) => (message.into_owned(), ours),
                }
            }
            Some(RelayMessage::Notice(notice)) => {
                let last = notice.starts_with("ERROR:");
                (format!("notice: {notice}"), last)
            }
            Some(RelayMessage::Auth { challenge }) => (format!("auth: {challenge}"), false),
            Some(RelayMessage::Closed { message, .. }) => (format!("closed: {message}"), true),
            _ => continue,
        };
        let reason = refusal.get_or_insert(reason);
        if last {
            return Ok(Err(reason.clone()));
        }
    }

    Ok(Err(refusal.take().unwrap_or_else(|| "no OK frame received".to_owned())))
}

/// One relay's answer to a calendar event, the PHP `NostrRelayAnswer`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub relay: String,
    pub accepted: bool,
    /// The relay's message or the reason, control characters folded and clipped; none when empty.
    pub message: Option<String>,
    /// False when the relay was not asked at all.
    pub offered: bool,
}

impl Answer {
    fn offered(delivery: Delivery) -> Self {
        Self {
            relay: delivery.relay,
            accepted: delivery.accepted,
            message: clip(&delivery.message),
            offered: true,
        }
    }

    fn skipped(relay: &str, reason: &str) -> Self {
        Self {
            relay: relay.to_owned(),
            accepted: false,
            message: clip(reason),
            offered: false,
        }
    }
}

const MAX_MESSAGE_CHARS: usize = 500;

/// `preg_replace('/[\x00-\x1F\x7F]+/', ' ', ..)`, trimmed and cut at 500 characters.
fn clip(message: &str) -> Option<String> {
    if message.is_empty() {
        return None;
    }
    let mut folded = String::with_capacity(message.len());
    let mut in_run = false;
    for c in message.chars() {
        if c.is_ascii_control() {
            if !in_run {
                folded.push(' ');
            }
            in_run = true;
        } else {
            folded.push(c);
            in_run = false;
        }
    }

    Some(php::trim(&folded).chars().take(MAX_MESSAGE_CHARS).collect())
}

/// What every relay made of one event, the PHP `NostrBroadcastResult`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Broadcast {
    pub answers: Vec<Answer>,
}

impl Broadcast {
    pub fn accepted_count(&self) -> usize {
        self.answers.iter().filter(|answer| answer.accepted).count()
    }

    pub fn reached(&self, quorum: usize) -> bool {
        self.accepted_count() >= quorum.max(1)
    }

    /// `1/2 accepted; wss://relay.example: blocked: not on the allow list`.
    pub fn summary(&self) -> String {
        let mut parts = vec![format!("{}/{} accepted", self.accepted_count(), self.answers.len())];
        for answer in self.answers.iter().filter(|answer| !answer.accepted) {
            parts.push(format!(
                "{}: {}",
                answer.relay,
                answer.message.as_deref().unwrap_or("no answer")
            ));
        }

        parts.join("; ")
    }
}

/// The PHP `NostrEventTransmitter`: offers each event to every relay, and lets a relay that refused
/// two events in a row sit out the rest of the run instead of being pressed further.
#[derive(Debug, Default)]
pub struct Transmitter {
    consecutive_refusals: HashMap<String, u32>,
}

impl Transmitter {
    /// Per relay; all relays are asked at once.
    pub const TIMEOUT: Duration = Duration::from_secs(8);

    pub const MAX_CONSECUTIVE_REFUSALS: u32 = 2;

    pub async fn transmit(&mut self, event: &Event, relays: &[String]) -> Broadcast {
        let relays = normalise_list(relays);
        let (offered, sitting_out): (Vec<String>, Vec<String>) = relays
            .iter()
            .cloned()
            .partition(|relay| self.refusals(relay) < Self::MAX_CONSECUTIVE_REFUSALS);
        let mut deliveries = publish(event, &offered, Self::TIMEOUT).await.into_iter();

        let mut answers = Vec::with_capacity(relays.len());
        for relay in &relays {
            if sitting_out.contains(relay) {
                let reason = format!(
                    "not offered: relay refused {} events in a row in this run",
                    Self::MAX_CONSECUTIVE_REFUSALS
                );
                answers.push(Answer::skipped(relay, &reason));
            } else if let Some(delivery) = deliveries.next() {
                let refusals = self.consecutive_refusals.entry(relay.clone()).or_default();
                *refusals = if delivery.accepted { 0 } else { *refusals + 1 };
                answers.push(Answer::offered(delivery));
            }
        }

        Broadcast { answers }
    }

    fn refusals(&self, relay: &str) -> u32 {
        self.consecutive_refusals.get(relay).copied().unwrap_or(0)
    }
}

/// `NostrRelays::normalise`: the scheme and host lowercased and a trailing slash dropped, so
/// `wss://Relay.example/` and `wss://relay.example` are one relay. Anything else stays as it is.
pub fn normalise(url: &str) -> String {
    let url = php::trim(url);
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_owned();
    };
    let scheme = scheme.to_ascii_lowercase();
    let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    if !matches!(scheme.as_str(), "ws" | "wss") || host.is_empty() || path.contains('\n') {
        return url.to_owned();
    }

    format!("{scheme}://{}{}", host.to_ascii_lowercase(), path.trim_end_matches('/'))
}

/// `NostrRelays::normaliseList`: blank entries dropped, each relay once, in the order first seen.
pub fn normalise_list(urls: &[String]) -> Vec<String> {
    let mut relays: Vec<String> = Vec::new();
    for url in urls.iter().filter(|url| !php::trim(url).is_empty()) {
        let relay = normalise(url);
        if !relays.contains(&relay) {
            relays.push(relay);
        }
    }

    relays
}

/// Ask every relay for the filter; per relay, in the given order, the events whose id and
/// signature check out. A relay that fails or runs out of time contributes what it sent so far.
pub async fn query(relays: &[String], filter: &Filter, timeout: Duration) -> Vec<Vec<Event>> {
    join_all(relays.iter().map(|relay| query_relay(relay, filter, timeout)))
        .await
        .into_iter()
        .map(|(events, _)| events)
        .collect()
}

/// `query`, and per relay whether it answered completely, with an `EOSE` in time.
pub async fn query_answered(relays: &[String], filter: &Filter, timeout: Duration) -> Vec<(Vec<Event>, bool)> {
    join_all(relays.iter().map(|relay| query_relay(relay, filter, timeout))).await
}

async fn query_relay(relay: &str, filter: &Filter, timeout: Duration) -> (Vec<Event>, bool) {
    let mut events = Vec::new();
    let outcome = tokio::time::timeout(
        timeout,
        read_until_eose(
            relay,
            std::slice::from_ref(filter),
            Checks::Verify,
            timeout,
            &mut events,
        ),
    )
    .await;
    let answered = match outcome {
        Ok(Ok(End::Silent)) | Err(_) => {
            tracing::warn!(relay, "Nostr relay query timed out");
            false
        }
        Ok(Ok(end)) => matches!(end, End::StoredEvents),
        Ok(Err(error)) => {
            tracing::warn!(relay, %error, "Nostr relay query failed");
            false
        }
    };

    (events, answered)
}

/// What one relay holds for a filter, the PHP `NostrRelayReadResult`: complete only when the relay
/// ended its stored events with an `EOSE` for the subscription, so an absent copy means absent.
#[derive(Debug, Clone)]
pub struct Read {
    pub events: Vec<Event>,
    /// Why the answer is incomplete; none when it is complete.
    pub failure: Option<String>,
}

impl Read {
    pub fn is_complete(&self) -> bool {
        self.failure.is_none()
    }
}

/// The filters one `REQ` carries at most, the PHP `NostrRelayReader::MAX_FILTERS_PER_REQUEST`:
/// relay.damus.io answered 40 with EOSE, nos.lol refused 250.
pub const MAX_FILTERS_PER_REQUEST: usize = 40;

/// Ask one relay for the filters, the PHP `NostrRelayReader::read`: one subscription per
/// [`MAX_FILTERS_PER_REQUEST`] filters, and complete only when every one of them ended with its
/// own `EOSE`. `timeout` is the silence a subscription may keep, as swentel applied it per
/// receive in the PHP app: a relay that keeps sending is bounded by the filters' `limit`.
pub async fn read(relay: &str, filters: &[Filter], timeout: Duration) -> Read {
    read_checked(relay, filters, timeout, Checks::Verify).await
}

/// [`read`] without checking ids and signatures, for a caller that rejects most events on their
/// tags first and verifies the rest within a budget of its own.
pub async fn read_unverified(relay: &str, filters: &[Filter], timeout: Duration) -> Read {
    read_checked(relay, filters, timeout, Checks::None).await
}

async fn read_checked(relay: &str, filters: &[Filter], timeout: Duration, checks: Checks) -> Read {
    let mut events = Vec::new();
    for chunk in filters.chunks(MAX_FILTERS_PER_REQUEST) {
        let failure = match read_until_eose(relay, chunk, checks, timeout, &mut events).await {
            Ok(End::StoredEvents) => continue,
            Ok(End::Closed(message)) => format!("closed: {message}"),
            Ok(End::Disconnected) => "no EOSE for subscription".to_owned(),
            Ok(End::Silent) => format!("exception: no frame within {} s", timeout.as_secs()),
            Err(error) => format!("exception: {error}"),
        };

        return Read {
            events: Vec::new(),
            failure: Some(failure),
        };
    }

    Read { events, failure: None }
}

/// Whether the reader checks each event's id and signature before keeping it.
#[derive(Clone, Copy)]
enum Checks {
    Verify,
    None,
}

/// How a subscription ended.
enum End {
    StoredEvents,
    Closed(String),
    Disconnected,
    /// Nothing arrived for the idle timeout.
    Silent,
}

async fn read_until_eose(
    relay: &str,
    filters: &[Filter],
    checks: Checks,
    idle: Duration,
    events: &mut Vec<Event>,
) -> Result<End, RelayError> {
    let subscription = SubscriptionId::generate();
    let opened = tokio::time::timeout(idle, async {
        let mut socket = connect(relay).await?;
        socket
            .send(Message::text(
                ClientMessage::req(subscription.clone(), filters.to_vec()).as_json(),
            ))
            .await?;
        Ok::<_, RelayError>(socket)
    })
    .await;
    let Ok(socket) = opened else {
        return Ok(End::Silent);
    };
    let mut socket = socket?;

    loop {
        let Ok(message) = tokio::time::timeout(idle, socket.next()).await else {
            return Ok(End::Silent);
        };
        let Some(message) = message else {
            break;
        };
        match relay_message(message?) {
            Some(RelayMessage::Event { subscription_id, event }) if *subscription_id == subscription => match checks {
                Checks::None => events.push(event.into_owned()),
                Checks::Verify => match event.verify() {
                    Ok(()) => events.push(event.into_owned()),
                    Err(error) => tracing::warn!(relay, %error, "Nostr relay sent an event that does not verify"),
                },
            },
            Some(RelayMessage::EndOfStoredEvents(subscription_id)) if *subscription_id == subscription => {
                let _ = socket
                    .send(Message::text(ClientMessage::close(subscription).as_json()))
                    .await;
                let _ = socket.close(None).await;
                return Ok(End::StoredEvents);
            }
            Some(RelayMessage::Closed {
                subscription_id,
                message,
            }) if *subscription_id == subscription => return Ok(End::Closed(message.into_owned())),
            _ => {}
        }
    }

    Ok(End::Disconnected)
}

/// A text frame as a NIP-01 relay message; pings, binary frames and anything rust-nostr cannot
/// read (malformed JSON, an unknown verb, an event that does not parse) are skipped.
fn relay_message(message: Message) -> Option<RelayMessage<'static>> {
    let Message::Text(text) = message else {
        return None;
    };
    match RelayMessage::from_json(text.as_str()) {
        Ok(message) => Some(message),
        Err(error) => with_empty_reason(text.as_str()).or_else(|| {
            tracing::warn!(%error, "Nostr relay sent a message that is not NIP-01");
            None
        }),
    }
}

/// An `OK` or `CLOSED` frame whose message is missing or not a string, read with an empty one as
/// the PHP app did; NIP-01 requires the message, so rust-nostr refuses such a frame.
fn with_empty_reason(text: &str) -> Option<RelayMessage<'static>> {
    let mut frame: Vec<Value> = serde_json::from_str(text).ok()?;
    let reason = match frame.first()?.as_str()? {
        "OK" => 3,
        "CLOSED" => 2,
        _ => return None,
    };
    frame.resize(frame.len().max(reason + 1), Value::Null);
    if !frame[reason].is_string() {
        frame[reason] = Value::String(String::new());
    }

    serde_json::from_value(Value::Array(frame)).ok()
}

trait Io: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Io for T {}

type Socket = WebSocketStream<Box<dyn Io>>;

async fn connect(relay: &str) -> Result<Socket, RelayError> {
    let request = relay.into_client_request()?;
    let uri = request.uri();
    let secure = match uri.scheme_str() {
        Some("wss") => true,
        Some("ws") => false,
        _ => return Err(RelayError::Url),
    };
    let host = uri
        .host()
        .ok_or(RelayError::Url)?
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_owned();
    let port = uri.port_u16().unwrap_or(if secure { 443 } else { 80 });

    let tcp = TcpStream::connect((host.as_str(), port)).await?;
    let stream: Box<dyn Io> = if secure {
        let name = ServerName::try_from(host).map_err(|_| RelayError::Url)?;
        let config = tls_config().map_err(RelayError::Tls)?;
        Box::new(TlsConnector::from(config).connect(name, tcp).await?)
    } else {
        Box::new(tcp)
    };
    let limits = WebSocketConfig::default()
        .max_message_size(Some(MAX_MESSAGE_BYTES))
        .max_frame_size(Some(MAX_MESSAGE_BYTES));
    let (socket, _) = tokio_tungstenite::client_async_with_config(request, stream, Some(limits)).await?;

    Ok(socket)
}

fn tls_config() -> Result<Arc<ClientConfig>, String> {
    static CONFIG: OnceLock<Result<Arc<ClientConfig>, String>> = OnceLock::new();

    CONFIG
        .get_or_init(|| {
            ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
                .with_safe_default_protocol_versions()
                .and_then(|builder| builder.with_platform_verifier())
                .map(|builder| Arc::new(builder.with_no_client_auth()))
                .map_err(|error| error.to_string())
        })
        .clone()
}

#[derive(Debug, thiserror::Error)]
enum RelayError {
    #[error("not a ws:// or wss:// relay URL")]
    Url,
    #[error("TLS setup failed: {0}")]
    Tls(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    WebSocket(#[from] tokio_tungstenite::tungstenite::Error),
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use nostr::key::Keys;

    use super::*;
    use crate::nostr::Payload;
    use crate::nostr::event::sign;

    /// A loopback relay that answers every published event with `["OK", <id>, true, message]`.
    fn relay_answering(message: &'static str) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut socket = tokio_tungstenite::tungstenite::accept(stream).unwrap();
            while let Ok(Message::Text(text)) = socket.read() {
                let frame: Value = serde_json::from_str(text.as_str()).unwrap();
                let ok = serde_json::json!(["OK", frame[1]["id"], true, message]);
                let _ = socket.send(Message::text(ok.to_string()));
            }
        });

        url
    }

    #[tokio::test]
    async fn an_ok_true_asking_for_auth_or_naming_a_restriction_is_a_refusal() {
        let payload = Payload {
            kind: 1,
            tags: Vec::new(),
            content: "gm".into(),
        };
        let event = sign(&payload, 1_700_000_000, &Keys::generate());

        for (message, accepted) in [
            ("", true),
            ("duplicate: already have it", true),
            ("auth-required: sign in first", false),
            ("restricted: members only", false),
        ] {
            let deliveries = publish(&event, &[relay_answering(message)], Duration::from_secs(5)).await;
            assert_eq!(
                (deliveries[0].sent, deliveries[0].accepted),
                (true, accepted),
                "{message}"
            );
        }
    }

    /// A loopback relay that answers each frame it receives with `reply(frame)` and then hangs up,
    /// on every connection; it counts the events published to it.
    fn relay_replying(reply: impl Fn(&Value) -> Vec<Value> + Send + Sync + 'static) -> (String, Arc<AtomicUsize>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let reply = Arc::new(reply);
        let events = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&events);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (reply, counter) = (Arc::clone(&reply), Arc::clone(&counter));
                std::thread::spawn(move || {
                    let mut socket = tokio_tungstenite::tungstenite::accept(stream).unwrap();
                    if let Ok(Message::Text(text)) = socket.read() {
                        let frame: Value = serde_json::from_str(text.as_str()).unwrap();
                        if frame[0] == "EVENT" {
                            counter.fetch_add(1, Ordering::SeqCst);
                        }
                        for answer in reply(&frame) {
                            let _ = socket.send(Message::text(answer.to_string()));
                        }
                    }
                    let _ = socket.close(None);
                    let _ = socket.flush();
                });
            }
        });

        (url, events)
    }

    /// What a loopback relay answers to the one frame it reads.
    type Reply = fn(&Value) -> Vec<Value>;

    fn note() -> Event {
        let payload = Payload {
            kind: 31923,
            tags: vec![vec!["d".into(), "meetup-event-1".into()]],
            content: "gm".into(),
        };

        sign(&payload, 1_700_000_000, &Keys::generate())
    }

    #[tokio::test]
    async fn only_an_ok_true_naming_the_event_is_an_acceptance() {
        let event = note();
        let id = event.id.to_hex();
        let other = "b".repeat(64);
        let cases: Vec<(Vec<Value>, bool, &str)> = vec![
            (vec![serde_json::json!(["OK", id, true, ""])], true, ""),
            // swentel counted each of these as a success, the defect of 2026-11-17.
            (
                vec![serde_json::json!(["NOTICE", "rate-limited: slow down"])],
                false,
                "rate-limited: slow down",
            ),
            (vec![serde_json::json!(["AUTH", "challenge-string"])], false, "auth"),
            (
                vec![serde_json::json!(["OK", other, true, ""])],
                false,
                "another event id",
            ),
            (
                vec![serde_json::json!(["OK", id, false, "blocked: pubkey not admitted"])],
                false,
                "blocked: pubkey not admitted",
            ),
            (Vec::new(), false, "no OK frame"),
            // The first refusal is the reason, and a later OK true for this event still counts.
            (
                vec![
                    serde_json::json!(["NOTICE", "slow down"]),
                    serde_json::json!(["OK", id, true, ""]),
                ],
                true,
                "",
            ),
        ];

        for (frames, accepted, message) in cases {
            let (relay, _) = relay_replying(move |_| frames.clone());
            let answers = Transmitter::default().transmit(&event, &[relay]).await;
            let answer = &answers.answers[0];
            assert_eq!(answer.accepted, accepted, "{answer:?}");
            assert!(
                answer.message.as_deref().unwrap_or_default().contains(message),
                "{answer:?}"
            );
        }
    }

    #[tokio::test]
    async fn every_relay_is_asked_and_one_that_refused_twice_in_a_row_sits_out() {
        let event = note();
        let (closed, closed_offers) = relay_replying(|frame| {
            vec![serde_json::json!([
                "OK",
                frame[1]["id"],
                false,
                "blocked: not on the whitelist"
            ])]
        });
        let (open, open_offers) = relay_replying(|frame| vec![serde_json::json!(["OK", frame[1]["id"], true, ""])]);
        let relays = [closed.clone(), format!("{open}/")];
        let mut transmitter = Transmitter::default();

        let first = transmitter.transmit(&event, &relays).await;
        transmitter.transmit(&event, &relays).await;
        let third = transmitter.transmit(&event, &relays).await;

        let accepted: Vec<&str> = first
            .answers
            .iter()
            .filter(|answer| answer.accepted)
            .map(|answer| answer.relay.as_str())
            .collect();
        assert_eq!(accepted, [open.as_str()]);
        assert!(first.reached(1) && !first.reached(2));
        assert!(first.summary().contains("blocked: not on the whitelist"));
        let offers = (closed_offers.load(Ordering::SeqCst), open_offers.load(Ordering::SeqCst));
        assert_eq!(offers, (2, 3));
        let closed_answer = third.answers.iter().find(|answer| answer.relay == closed).unwrap();
        assert!(!closed_answer.offered);
    }

    #[tokio::test]
    async fn a_read_is_complete_only_with_its_own_eose() {
        let filter = Filter::new().kind(nostr::event::Kind::from(31923u16));
        let read = async |reply: Reply| {
            let (relay, _) = relay_replying(reply);
            super::read(&relay, std::slice::from_ref(&filter), Duration::from_secs(5)).await
        };

        let stored = read(|frame| {
            vec![
                serde_json::json!(["EVENT", frame[1], serde_json::to_value(note()).unwrap()]),
                serde_json::json!(["EOSE", frame[1]]),
            ]
        })
        .await;
        assert!(stored.is_complete());
        assert_eq!(stored.events.len(), 1);
        // Nothing stored is a real zero.
        assert!(
            read(|frame| vec![serde_json::json!(["EOSE", frame[1]])])
                .await
                .is_complete()
        );

        let failures: [(Reply, &str); 3] = [
            (|_| vec![serde_json::json!(["EOSE", "someone-else"])], "no EOSE"),
            (
                |frame| {
                    vec![serde_json::json!([
                        "CLOSED",
                        frame[1],
                        "auth-required: authentication is required"
                    ])]
                },
                "auth-required",
            ),
            (
                |_| vec![serde_json::json!(["NOTICE", "ERROR: too many concurrent REQs"])],
                "no EOSE",
            ),
        ];
        for (reply, failure) in failures {
            let read = read(reply).await;
            assert!(!read.is_complete() && read.events.is_empty(), "{:?}", read.failure);
            assert!(read.failure.as_deref().unwrap().contains(failure), "{:?}", read.failure);
        }
    }

    #[tokio::test]
    async fn a_read_asks_forty_filters_per_request_and_counts_only_when_every_request_ended() {
        let filters = vec![Filter::new().kind(nostr::event::Kind::from(31925u16)); 95];
        let sizes = Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen = Arc::clone(&sizes);
        let (relay, _) = relay_replying(move |frame| {
            seen.lock().unwrap().push(frame.as_array().unwrap().len() - 2);
            vec![
                serde_json::json!(["EVENT", frame[1], serde_json::to_value(note()).unwrap()]),
                serde_json::json!(["EOSE", frame[1]]),
            ]
        });

        let read = super::read(&relay, &filters, Duration::from_secs(5)).await;
        assert_eq!(MAX_FILTERS_PER_REQUEST, 40);
        assert_eq!(*sizes.lock().unwrap(), [40, 40, 15]);
        assert!(read.is_complete());
        assert_eq!(read.events.len(), 3);

        // The third request goes unanswered: the events of the first two do not count either.
        let answered = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&answered);
        let (relay, _) = relay_replying(move |frame| {
            let mut frames = vec![serde_json::json!([
                "EVENT",
                frame[1],
                serde_json::to_value(note()).unwrap()
            ])];
            if counter.fetch_add(1, Ordering::SeqCst) < 2 {
                frames.push(serde_json::json!(["EOSE", frame[1]]));
            }
            frames
        });
        let read = super::read(&relay, &filters, Duration::from_secs(5)).await;
        assert!(!read.is_complete() && read.events.is_empty(), "{read:?}");
        assert_eq!(read.failure.as_deref(), Some("no EOSE for subscription"));
    }

    fn read(frame: Value) -> Option<RelayMessage<'static>> {
        relay_message(Message::text(frame.to_string()))
    }

    #[test]
    fn an_ok_or_closed_without_its_message_reads_as_an_empty_one() {
        let id = "ab".repeat(32);

        let ok = read(serde_json::json!(["OK", id, true]));
        assert!(matches!(ok, Some(RelayMessage::Ok { status: true, message, .. }) if message.is_empty()));
        let refused = read(serde_json::json!(["OK", id, false, null]));
        assert!(matches!(refused, Some(RelayMessage::Ok { status: false, message, .. }) if message.is_empty()));
        let closed = read(serde_json::json!(["CLOSED", "portal"]));
        assert!(matches!(closed, Some(RelayMessage::Closed { message, .. }) if message.is_empty()));

        assert!(read(serde_json::json!(["OK", id])).is_none());
        assert!(read(serde_json::json!(["EOSE"])).is_none());
    }
}
