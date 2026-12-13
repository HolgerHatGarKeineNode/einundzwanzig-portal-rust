//! A Nostr relay on 127.0.0.1 so no test reaches a real one. It answers every `REQ` with all of
//! its events, ignoring the filter as a careless or hostile relay might, unless it was started
//! with [`FakeRelay::matching`], and records every frame it receives.

#![allow(dead_code)]

use std::collections::VecDeque;
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex};
use std::task::{Poll, Waker};
use std::thread;
use std::time::Duration;

use k256::schnorr::{Signature, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio_tungstenite::tungstenite::{Message, accept};

/// How the relay answers a published `EVENT`.
#[derive(Debug, Clone, Copy)]
pub enum Answer {
    Accept,
    /// `OK false` with a reason.
    Refuse,
    /// `OK true`, but asking for NIP-42 authentication first, which swentel counted as refused.
    AuthRequired,
    /// No answer at all; the client runs into its timeout.
    Silent,
}

pub struct FakeRelay {
    pub url: String,
    state: Arc<State>,
}

/// What the relay holds and how it answers, shared with the connections it serves.
struct State {
    events: Mutex<Vec<Value>>,
    frames: Mutex<Vec<Value>>,
    script: Mutex<VecDeque<bool>>,
    answer: Answer,
    refusal: Mutex<String>,
    refused_d_tags: Mutex<Vec<String>>,
    /// Which frames' answers wait for `release`, while held.
    held: Mutex<Option<FrameTest>>,
    released: Condvar,
    /// Woken by every frame received, for `received`.
    arrival: Mutex<Option<Waker>>,
    pace: Mutex<Duration>,
    matching: bool,
    pushed: Mutex<Vec<Value>>,
    hang_up_from: Mutex<Option<usize>>,
}

/// Whether a received frame is one a test cares about.
type FrameTest = Box<dyn Fn(&Value) -> bool + Send>;

impl FakeRelay {
    /// A relay serving `events` to every subscription and accepting what is published.
    pub fn serving(events: Vec<Value>) -> Self {
        Self::start(events, Answer::Accept, false)
    }

    /// A relay with no events that answers published events with `answer`.
    pub fn answering(answer: Answer) -> Self {
        Self::start(Vec::new(), answer, false)
    }

    /// A relay answering each `REQ` with only the events that match one of its filters, by
    /// NIP-01's rules for `ids`, `kinds`, `authors`, `since`, `until` and `#<letter>`.
    pub fn matching(events: Vec<Value>) -> Self {
        Self::start(events, Answer::Accept, true)
    }

    fn start(events: Vec<Value>, answer: Answer, matching: bool) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free local port");
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let state = Arc::new(State {
            events: Mutex::new(events),
            frames: Mutex::new(Vec::new()),
            script: Mutex::new(VecDeque::new()),
            answer,
            refusal: Mutex::new("blocked: not on the allow list".to_owned()),
            refused_d_tags: Mutex::new(Vec::new()),
            held: Mutex::new(None),
            released: Condvar::new(),
            arrival: Mutex::new(None),
            pace: Mutex::new(Duration::ZERO),
            matching,
            pushed: Mutex::new(Vec::new()),
            hang_up_from: Mutex::new(None),
        });
        let shared = Arc::clone(&state);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let state = Arc::clone(&shared);
                thread::spawn(move || serve(stream, &state));
            }
        });

        Self { url, state }
    }

    /// Answer the next published events with these, accepting or refusing each in turn; after
    /// them the relay answers as it was started to.
    pub fn answer_next(&self, accepted: &[bool]) {
        *self.state.script.lock().unwrap() = accepted.iter().copied().collect();
    }

    /// The text of every `OK false` from now on.
    pub fn refuse_with(&self, message: &str) {
        *self.state.refusal.lock().unwrap() = message.to_owned();
    }

    /// Refuse every published event whose `d` tag is one of these, whatever else the relay does;
    /// an empty list lifts it.
    pub fn refuse_d_tags(&self, d_tags: &[String]) {
        *self.state.refused_d_tags.lock().unwrap() = d_tags.to_vec();
    }

    /// Serve these events to every subscription from now on.
    pub fn hold(&self, events: Vec<Value>) {
        *self.state.events.lock().unwrap() = events;
    }

    /// Answer no frame of this type (`"EVENT"`, `"REQ"`) until `release`, so a test can act at the
    /// moment the client waits for that answer instead of guessing it with a sleep. A relay list
    /// lookup is answered at once: it is not the read a test waits for.
    pub fn hold_answers_to(&self, frame_type: &str) {
        let frame_type = frame_type.to_owned();
        self.hold_answers_where(move |frame| frame[0] == frame_type.as_str() && !is_relay_list_lookup(frame));
    }

    /// Answer no frame for which `held` is true until `release`.
    pub fn hold_answers_where(&self, held: impl Fn(&Value) -> bool + Send + 'static) {
        *self.state.held.lock().unwrap() = Some(Box::new(held));
    }

    /// Let the held answers go, and answer at once from now on.
    pub fn release(&self) {
        *self.state.held.lock().unwrap() = None;
        self.state.released.notify_all();
    }

    /// Resolves once a frame of this type has been received, a relay list lookup aside.
    pub async fn received(&self, frame_type: &str) {
        self.received_where(|frame| frame[0] == frame_type && !is_relay_list_lookup(frame))
            .await;
    }

    /// Resolves once a frame for which `wanted` is true has been received.
    pub async fn received_where(&self, wanted: impl Fn(&Value) -> bool) {
        std::future::poll_fn(|context| {
            let mut arrival = self.state.arrival.lock().unwrap();
            if self.frames().iter().any(&wanted) {
                return Poll::Ready(());
            }
            *arrival = Some(context.waker().clone());
            Poll::Pending
        })
        .await;
    }

    /// Wait this long before each frame of an answer to a `REQ`, as a relay trickling its events does.
    pub fn pace(&self, pace: Duration) {
        *self.state.pace.lock().unwrap() = pace;
    }

    /// Send these with the next `REQ` whatever its filters ask for, once, as a push arrives once.
    pub fn push_once(&self, events: Vec<Value>) {
        *self.state.pushed.lock().unwrap() = events;
    }

    /// From the `REQ` with this zero-based index on, send the events and hang up without an
    /// `EOSE`; `Some(0)` withholds it from every subscription, `None` lifts it.
    pub fn hang_up_from(&self, index: Option<usize>) {
        *self.state.hang_up_from.lock().unwrap() = index;
    }

    /// The filters of every `REQ`, one list per subscription, without the lookups of the
    /// publishing key's relay list (see [`FakeRelay::relay_list_lookups`]).
    pub fn requests(&self) -> Vec<Vec<Value>> {
        self.frames()
            .into_iter()
            .filter(|frame| frame[0] == "REQ" && !is_relay_list_lookup(frame))
            .map(|frame| frame.as_array().unwrap()[2..].to_vec())
            .collect()
    }

    /// The `REQ`s for a NIP-65 relay list (kind 10002), which every publishing command sends first.
    pub fn relay_list_lookups(&self) -> Vec<Value> {
        self.frames()
            .into_iter()
            .filter(|frame| frame[0] == "REQ" && is_relay_list_lookup(frame))
            .map(|frame| frame[2].clone())
            .collect()
    }

    /// Every frame received, in order.
    pub fn frames(&self) -> Vec<Value> {
        self.state.frames.lock().unwrap().clone()
    }

    /// The events published to this relay.
    pub fn published(&self) -> Vec<Value> {
        self.frames()
            .into_iter()
            .filter(|frame| frame[0] == "EVENT")
            .map(|frame| frame[1].clone())
            .collect()
    }

    /// The filters of every subscription opened on this relay, without the relay list lookups.
    pub fn filters(&self) -> Vec<Value> {
        self.frames()
            .into_iter()
            .filter(|frame| frame[0] == "REQ" && !is_relay_list_lookup(frame))
            .map(|frame| frame[2].clone())
            .collect()
    }
}

fn is_relay_list_lookup(frame: &Value) -> bool {
    frame[2]["kinds"] == json!([10002])
}

/// A `ws://` URL on which nothing listens, so connecting fails at once.
pub fn dead_relay() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    drop(listener);
    url
}

fn serve(stream: TcpStream, state: &State) {
    let Ok(mut socket) = accept(stream) else {
        return;
    };
    while let Ok(message) = socket.read() {
        let Message::Text(text) = message else {
            continue;
        };
        let Ok(frame) = serde_json::from_str::<Value>(text.as_str()) else {
            continue;
        };
        state.frames.lock().unwrap().push(frame.clone());
        if let Some(waker) = state.arrival.lock().unwrap().take() {
            waker.wake();
        }
        let mut held = state.held.lock().unwrap();
        while held.as_ref().is_some_and(|held| held(&frame)) {
            held = state.released.wait(held).unwrap();
        }
        drop(held);
        let reply = |socket: &mut tokio_tungstenite::tungstenite::WebSocket<TcpStream>, frame: Value| {
            socket.send(Message::text(frame.to_string()))
        };
        match frame[0].as_str() {
            // The publishing key's relay list: what matches, and none of a test's scripted answers.
            Some("REQ") if is_relay_list_lookup(&frame) => {
                let subscription = &frame[1];
                let filter = &frame[2];
                let events: Vec<Value> = state
                    .events
                    .lock()
                    .unwrap()
                    .iter()
                    .filter(|event| matches(event, filter))
                    .cloned()
                    .collect();
                for event in events {
                    if reply(&mut socket, json!(["EVENT", subscription, event])).is_err() {
                        return;
                    }
                }
                if reply(&mut socket, json!(["EOSE", subscription])).is_err() {
                    return;
                }
            }
            Some("REQ") => {
                let subscription = &frame[1];
                let filters = &frame.as_array().unwrap()[2..];
                let mut events: Vec<Value> = state
                    .events
                    .lock()
                    .unwrap()
                    .iter()
                    .filter(|event| !state.matching || filters.iter().any(|filter| matches(event, filter)))
                    .cloned()
                    .collect();
                events.append(&mut state.pushed.lock().unwrap());
                let pace = *state.pace.lock().unwrap();
                for event in &events {
                    thread::sleep(pace);
                    if reply(&mut socket, json!(["EVENT", subscription, event])).is_err() {
                        return;
                    }
                }
                let index = state
                    .frames
                    .lock()
                    .unwrap()
                    .iter()
                    .filter(|frame| frame[0] == "REQ" && !is_relay_list_lookup(frame))
                    .count()
                    - 1;
                if state.hang_up_from.lock().unwrap().is_some_and(|from| index >= from) {
                    let _ = socket.close(None);
                    let _ = socket.flush();
                    return;
                }
                thread::sleep(pace);
                if reply(&mut socket, json!(["EOSE", subscription])).is_err() {
                    return;
                }
            }
            Some("EVENT") => {
                let id = &frame[1]["id"];
                let scripted = state.script.lock().unwrap().pop_front();
                let answer = match scripted {
                    _ if refused_d_tag(state, &frame[1]) => Answer::Refuse,
                    Some(true) => Answer::Accept,
                    Some(false) => Answer::Refuse,
                    None => state.answer,
                };
                let ok = match answer {
                    Answer::Accept => json!(["OK", id, true, ""]),
                    Answer::Refuse => json!(["OK", id, false, *state.refusal.lock().unwrap()]),
                    Answer::AuthRequired => json!(["OK", id, true, "auth-required: sign in first"]),
                    Answer::Silent => continue,
                };
                if reply(&mut socket, ok).is_err() {
                    return;
                }
            }
            _ => {}
        }
    }
}

/// NIP-01 filter matching for the keys the portal asks with; `limit` is not applied.
fn matches(event: &Value, filter: &Value) -> bool {
    let listed = |values: &Value, value: &Value| values.as_array().is_some_and(|values| values.contains(value));
    filter
        .as_object()
        .unwrap()
        .iter()
        .all(|(key, value)| match key.as_str() {
            "ids" => listed(value, &event["id"]),
            "kinds" => listed(value, &event["kind"]),
            "authors" => listed(value, &event["pubkey"]),
            "since" => event["created_at"].as_i64() >= value.as_i64(),
            "until" => event["created_at"].as_i64() <= value.as_i64(),
            "limit" => true,
            tag if tag.starts_with('#') => event["tags"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|tag_value| tag_value[0] == tag[1..] && listed(value, &tag_value[1])),
            _ => false,
        })
}

fn refused_d_tag(state: &State, event: &Value) -> bool {
    let refused = state.refused_d_tags.lock().unwrap();
    event["tags"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|tag| tag[0] == "d" && tag[1].as_str().is_some_and(|d_tag| refused.iter().any(|r| r == d_tag)))
}

/// A fresh throwaway key for one test.
pub fn test_key() -> SigningKey {
    let mut secret = [0u8; 32];
    getrandom::fill(&mut secret).unwrap();
    SigningKey::from_slice(&secret).unwrap()
}

/// The key whose secret is 32 times `byte`, the PHP app's fixture secrets `'22' × 32` and so on.
pub fn fixed_key(byte: u8) -> SigningKey {
    SigningKey::from_slice(&[byte; 32]).unwrap()
}

pub fn pubkey(key: &SigningKey) -> String {
    hex::encode(key.verifying_key().to_bytes())
}

pub fn npub(key: &SigningKey) -> String {
    app::login::nostr::npub(&pubkey(key)).unwrap()
}

/// An event signed by `key`, built by hand so the tests don't lean on the code under test.
pub fn signed(key: &SigningKey, kind: u32, created_at: i64, content: &str) -> Value {
    signed_with_tags(key, kind, created_at, &[], content)
}

/// `signed` with tags.
pub fn signed_with_tags(key: &SigningKey, kind: u32, created_at: i64, tags: &[Vec<String>], content: &str) -> Value {
    let pubkey = pubkey(key);
    let id = event_id(&pubkey, created_at, kind, tags, content);
    let sig = key.sign_raw(&id, &[0; 32]).unwrap();

    json!({
        "id": hex::encode(id),
        "pubkey": pubkey,
        "created_at": created_at,
        "kind": kind,
        "tags": tags,
        "content": content,
        "sig": hex::encode(sig.to_bytes()),
    })
}

/// A signed event as the tests read it off the wire, checked by hand like `signed` builds one, so
/// the proofs don't lean on the library the code under test signs with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub id: String,
    pub pubkey: String,
    pub created_at: i64,
    pub kind: u32,
    pub tags: Vec<Vec<String>>,
    pub content: String,
    pub sig: String,
}

impl Event {
    /// Whether the id is the NIP-01 hash of the fields and the signature is the author's.
    pub fn verify(&self) -> bool {
        let id = event_id(&self.pubkey, self.created_at, self.kind, &self.tags, &self.content);
        let (Ok(pubkey), Ok(sig)) = (hex::decode(&self.pubkey), hex::decode(&self.sig)) else {
            return false;
        };
        let (Ok(key), Ok(signature)) = (VerifyingKey::from_slice(&pubkey), Signature::try_from(sig.as_slice())) else {
            return false;
        };

        hex::encode(id) == self.id && key.verify_raw(&id, &signature).is_ok()
    }
}

/// SHA-256 over `[0, pubkey, created_at, kind, tags, content]` in NIP-01's serialization, which
/// keeps U+2028, U+2029 and `/` verbatim.
pub fn event_id(pubkey: &str, created_at: i64, kind: u32, tags: &[Vec<String>], content: &str) -> [u8; 32] {
    Sha256::digest(serde_json::to_string(&(0, pubkey, created_at, kind, tags, content)).unwrap()).into()
}
