//! A Nostr relay on 127.0.0.1 so no test reaches a real one. It answers every `REQ` with all of
//! its events, ignoring the filter as a careless or hostile relay might, and records every frame
//! it receives.

#![allow(dead_code)]

use std::collections::VecDeque;
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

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
    frames: Arc<Mutex<Vec<Value>>>,
    script: Arc<Mutex<VecDeque<bool>>>,
}

impl FakeRelay {
    /// A relay serving `events` to every subscription and accepting what is published.
    pub fn serving(events: Vec<Value>) -> Self {
        Self::start(events, Answer::Accept)
    }

    /// A relay with no events that answers published events with `answer`.
    pub fn answering(answer: Answer) -> Self {
        Self::start(Vec::new(), answer)
    }

    fn start(events: Vec<Value>, answer: Answer) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free local port");
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let frames = Arc::new(Mutex::new(Vec::new()));
        let script = Arc::new(Mutex::new(VecDeque::new()));
        let (log, answers) = (Arc::clone(&frames), Arc::clone(&script));
        let events = Arc::new(events);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (events, log, answers) = (Arc::clone(&events), Arc::clone(&log), Arc::clone(&answers));
                thread::spawn(move || serve(stream, &events, &log, &answers, answer));
            }
        });

        Self { url, frames, script }
    }

    /// Answer the next published events with these, accepting or refusing each in turn; after
    /// them the relay answers as it was started to.
    pub fn answer_next(&self, accepted: &[bool]) {
        *self.script.lock().unwrap() = accepted.iter().copied().collect();
    }

    /// Every frame received, in order.
    pub fn frames(&self) -> Vec<Value> {
        self.frames.lock().unwrap().clone()
    }

    /// The events published to this relay.
    pub fn published(&self) -> Vec<Value> {
        self.frames()
            .into_iter()
            .filter(|frame| frame[0] == "EVENT")
            .map(|frame| frame[1].clone())
            .collect()
    }

    /// The filters of every subscription opened on this relay.
    pub fn filters(&self) -> Vec<Value> {
        self.frames()
            .into_iter()
            .filter(|frame| frame[0] == "REQ")
            .map(|frame| frame[2].clone())
            .collect()
    }
}

/// A `ws://` URL on which nothing listens, so connecting fails at once.
pub fn dead_relay() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    drop(listener);
    url
}

fn serve(stream: TcpStream, events: &[Value], log: &Mutex<Vec<Value>>, script: &Mutex<VecDeque<bool>>, answer: Answer) {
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
        log.lock().unwrap().push(frame.clone());
        let reply = |socket: &mut tokio_tungstenite::tungstenite::WebSocket<TcpStream>, frame: Value| {
            socket.send(Message::text(frame.to_string()))
        };
        match frame[0].as_str() {
            Some("REQ") => {
                let subscription = &frame[1];
                for event in events {
                    if reply(&mut socket, json!(["EVENT", subscription, event])).is_err() {
                        return;
                    }
                }
                if reply(&mut socket, json!(["EOSE", subscription])).is_err() {
                    return;
                }
            }
            Some("EVENT") => {
                let id = &frame[1]["id"];
                let answer = match script.lock().unwrap().pop_front() {
                    Some(true) => Answer::Accept,
                    Some(false) => Answer::Refuse,
                    None => answer,
                };
                let ok = match answer {
                    Answer::Accept => json!(["OK", id, true, ""]),
                    Answer::Refuse => json!(["OK", id, false, "blocked: not on the allow list"]),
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

/// A fresh throwaway key for one test.
pub fn test_key() -> SigningKey {
    let mut secret = [0u8; 32];
    getrandom::fill(&mut secret).unwrap();
    SigningKey::from_slice(&secret).unwrap()
}

pub fn pubkey(key: &SigningKey) -> String {
    hex::encode(key.verifying_key().to_bytes())
}

pub fn npub(key: &SigningKey) -> String {
    app::login::nostr::npub(&pubkey(key)).unwrap()
}

/// An event signed by `key`, built by hand so the tests don't lean on the code under test.
pub fn signed(key: &SigningKey, kind: u32, created_at: i64, content: &str) -> Value {
    let pubkey = pubkey(key);
    let id = Sha256::digest(serde_json::to_string(&json!([0, pubkey, created_at, kind, [], content])).unwrap());
    let sig = key.sign_raw(&id, &[0; 32]).unwrap();

    json!({
        "id": hex::encode(id),
        "pubkey": pubkey,
        "created_at": created_at,
        "kind": kind,
        "tags": [],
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
