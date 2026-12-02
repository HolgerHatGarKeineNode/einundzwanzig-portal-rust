//! The string forms Carbon gives a UTC date, which the PHP API emits byte for byte.

use laravel::time::{Dates, Timestamp};

/// Carbon's `toJSON()`, the form a date attribute takes in a serialized model.
pub fn json(timestamp: &Timestamp) -> String {
    timestamp.format("%Y-%m-%dT%H:%M:%S%.6fZ")
}

/// Carbon's `toIso8601String()` of a UTC date.
pub fn iso8601(timestamp: &Timestamp) -> String {
    timestamp.format("%Y-%m-%dT%H:%M:%S+00:00")
}

/// The `Y-m-d H:i:s` text PDO returns for a `timestamp(0)` column, as in `withMin` aggregates.
pub fn sql(timestamp: &Timestamp) -> String {
    timestamp.format("%Y-%m-%d %H:%M:%S")
}

/// Carbon's `format('Y-m-d H:i')`.
pub fn minute(timestamp: &Timestamp) -> String {
    timestamp.format("%Y-%m-%d %H:%M")
}
