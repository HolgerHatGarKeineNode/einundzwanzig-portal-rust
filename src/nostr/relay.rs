//! A NIP-01 relay client: publish one event, or read the events matching a filter until EOSE.
//! Every relay gets its own connection, all relays are asked at once, and each answer is bounded
//! by a timeout; the PHP app asked them one after another and waited up to a minute per frame.
//! rust-nostr frames the messages and checks the events; the connection is our own, because
//! nostr-sdk's pool merges the relays' answers and counts an `OK true` asking for auth as accepted.

use std::borrow::Cow;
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
}

/// Send the event to every relay; one `Delivery` per relay, in the given order.
pub async fn publish(event: &Event, relays: &[String], timeout: Duration) -> Vec<Delivery> {
    join_all(relays.iter().map(|relay| publish_to(relay, event, timeout))).await
}

/// Whether any relay accepted the event, the PHP `NostrEventTransmitter::transmit`.
pub fn any_accepted(deliveries: &[Delivery]) -> bool {
    deliveries.iter().any(|delivery| delivery.accepted)
}

async fn publish_to(relay: &str, event: &Event, timeout: Duration) -> Delivery {
    let mut sent = false;
    let outcome = tokio::time::timeout(timeout, async {
        let mut socket = connect(relay).await?;
        socket
            .send(Message::text(ClientMessage::Event(Cow::Borrowed(event)).as_json()))
            .await?;
        sent = true;
        let accepted = await_ok(&mut socket, event).await?;
        let _ = socket.close(None).await;
        Ok::<_, RelayError>(accepted)
    })
    .await;

    let accepted = match outcome {
        Ok(Ok(accepted)) => accepted,
        Ok(Err(error)) => {
            tracing::warn!(relay, event = %event.id, %error, "Nostr relay refused or dropped the event");
            false
        }
        Err(_) => {
            tracing::warn!(relay, event = %event.id, "Nostr relay did not answer in time");
            false
        }
    };

    Delivery {
        relay: relay.to_owned(),
        sent,
        accepted,
    }
}

/// swentel's reading of the answer: `OK true` accepts unless the relay asks for authentication or
/// says the author is restricted; `OK false`, `CLOSED` and an `ERROR:` notice refuse.
async fn await_ok(socket: &mut Socket, event: &Event) -> Result<bool, RelayError> {
    while let Some(message) = socket.next().await {
        match relay_message(message?) {
            Some(RelayMessage::Ok {
                event_id,
                status,
                message,
            }) if event_id == event.id => {
                let gated = matches!(
                    MachineReadablePrefix::parse(&message),
                    Some(MachineReadablePrefix::AuthRequired | MachineReadablePrefix::Restricted)
                );
                return Ok(status && !gated);
            }
            Some(RelayMessage::Notice(notice)) if notice.starts_with("ERROR:") => return Ok(false),
            Some(RelayMessage::Closed { .. }) => return Ok(false),
            _ => {}
        }
    }

    Ok(false)
}

/// Ask every relay for the filter; per relay, in the given order, the events whose id and
/// signature check out. A relay that fails or runs out of time contributes what it sent so far.
pub async fn query(relays: &[String], filter: &Filter, timeout: Duration) -> Vec<Vec<Event>> {
    join_all(relays.iter().map(|relay| query_relay(relay, filter, timeout))).await
}

async fn query_relay(relay: &str, filter: &Filter, timeout: Duration) -> Vec<Event> {
    let mut events = Vec::new();
    let outcome = tokio::time::timeout(timeout, read_until_eose(relay, filter, &mut events)).await;
    match outcome {
        Ok(Ok(())) => {}
        Ok(Err(error)) => tracing::warn!(relay, %error, "Nostr relay query failed"),
        Err(_) => tracing::warn!(relay, "Nostr relay query timed out"),
    }

    events
}

async fn read_until_eose(relay: &str, filter: &Filter, events: &mut Vec<Event>) -> Result<(), RelayError> {
    let mut socket = connect(relay).await?;
    let subscription = SubscriptionId::generate();
    socket
        .send(Message::text(
            ClientMessage::req(subscription.clone(), vec![filter.clone()]).as_json(),
        ))
        .await?;

    while let Some(message) = socket.next().await {
        match relay_message(message?) {
            Some(RelayMessage::Event { subscription_id, event }) if *subscription_id == subscription => {
                match event.verify() {
                    Ok(()) => events.push(event.into_owned()),
                    Err(error) => tracing::warn!(relay, %error, "Nostr relay sent an event that does not verify"),
                }
            }
            Some(RelayMessage::EndOfStoredEvents(subscription_id)) if *subscription_id == subscription => {
                let _ = socket
                    .send(Message::text(ClientMessage::close(subscription).as_json()))
                    .await;
                let _ = socket.close(None).await;
                return Ok(());
            }
            Some(RelayMessage::Closed { subscription_id, .. }) if *subscription_id == subscription => return Ok(()),
            _ => {}
        }
    }

    Ok(())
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
