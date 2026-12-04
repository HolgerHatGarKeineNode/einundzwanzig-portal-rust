//! The warnings a command logs, caught on the test's own thread: the scheduler drops a command's
//! console output, so a log line is the only trace an operator gets of a failed run.
//!
//! One global subscriber hands every event to the capture of the thread it happens on. A
//! thread-local subscriber per test is not enough: tracing caches a callsite's interest for the
//! whole process, and a parallel test without a capture could leave the capturing one deaf to it
//! (18 of 40 runs of `nostr_notes` lost the warning; none did alone or on one test thread).

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::Debug;
use std::sync::{Arc, Mutex, Once};

use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Metadata, Subscriber};

thread_local! {
    static CAPTURE: RefCell<Option<Logs>> = const { RefCell::new(None) };
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub level: Level,
    pub message: String,
    pub fields: BTreeMap<String, String>,
}

impl Entry {
    pub fn field(&self, name: &str) -> Option<&str> {
        self.fields.get(name).map(String::as_str)
    }
}

#[derive(Clone, Default)]
pub struct Logs(Arc<Mutex<Vec<Entry>>>);

impl Logs {
    /// Record every event on this thread until the guard is dropped.
    pub fn capture() -> (Self, Capturing) {
        static ROUTER: Once = Once::new();
        ROUTER.call_once(|| {
            tracing::subscriber::set_global_default(Router).expect("no other global subscriber in a test binary");
        });
        let logs = Self::default();
        CAPTURE.with(|capture| *capture.borrow_mut() = Some(logs.clone()));

        (logs, Capturing(()))
    }

    pub fn warnings(&self) -> Vec<Entry> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .filter(|entry| entry.level == Level::WARN)
            .cloned()
            .collect()
    }

    /// The entries of any level with this message.
    pub fn logged(&self, message: &str) -> Vec<Entry> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .filter(|entry| entry.message == message)
            .cloned()
            .collect()
    }

    /// The warnings with this message.
    pub fn warned(&self, message: &str) -> Vec<Entry> {
        self.warnings()
            .into_iter()
            .filter(|entry| entry.message == message)
            .collect()
    }
}

/// Ends the capture of its thread when dropped.
pub struct Capturing(());

impl Drop for Capturing {
    fn drop(&mut self) {
        CAPTURE.with(|capture| capture.borrow_mut().take());
    }
}

/// The global subscriber: interested in everything, recording only on a capturing thread.
struct Router;

impl Subscriber for Router {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }

    fn record(&self, _: &Id, _: &Record<'_>) {}

    fn record_follows_from(&self, _: &Id, _: &Id) {}

    fn event(&self, event: &Event<'_>) {
        let Some(logs) = CAPTURE.with(|capture| capture.borrow().clone()) else {
            return;
        };
        let mut fields = Fields::default();
        event.record(&mut fields);
        let message = fields.0.remove("message").unwrap_or_default();
        logs.0.lock().unwrap().push(Entry {
            level: *event.metadata().level(),
            message,
            fields: fields.0,
        });
    }

    fn enter(&self, _: &Id) {}

    fn exit(&self, _: &Id) {}
}

#[derive(Default)]
struct Fields(BTreeMap<String, String>);

impl Visit for Fields {
    fn record_str(&mut self, field: &Field, value: &str) {
        self.0.insert(field.name().to_owned(), value.to_owned());
    }

    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        self.0.insert(field.name().to_owned(), format!("{value:?}"));
    }
}
