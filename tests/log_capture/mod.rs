//! The warnings a command logs, caught on the test's own thread: the scheduler drops a command's
//! console output, so a log line is the only trace an operator gets of a failed run.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fmt::Debug;
use std::sync::{Arc, LazyLock, Mutex};

use tracing::Dispatch;
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::subscriber::DefaultGuard;
use tracing::{Event, Level, Metadata, Subscriber};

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

static KEEP_INTEREST_SHARED: LazyLock<[Dispatch; 2]> =
    LazyLock::new(|| [Dispatch::new(Logs::default()), Dispatch::new(Logs::default())]);

impl Logs {
    /// Record every event on this thread until the guard is dropped.
    pub fn capture() -> (Self, DefaultGuard) {
        // While only one dispatcher is alive, tracing-core decides a log line's interest from the
        // subscriber of whichever test thread reaches it first, which switched INFO lines off for
        // good under parallel tests; two idle dispatchers that never drop keep it asking all.
        LazyLock::force(&KEEP_INTEREST_SHARED);
        let logs = Self::default();
        let guard = tracing::subscriber::set_default(logs.clone());

        (logs, guard)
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

impl Subscriber for Logs {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }

    fn record(&self, _: &Id, _: &Record<'_>) {}

    fn record_follows_from(&self, _: &Id, _: &Id) {}

    fn event(&self, event: &Event<'_>) {
        let mut fields = Fields::default();
        event.record(&mut fields);
        let message = fields.0.remove("message").unwrap_or_default();
        self.0.lock().unwrap().push(Entry {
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
