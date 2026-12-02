use laravel::time::Timestamp;
use laravel::time::tz::TimeZone;
use serde::Serialize;

/// A moment in the viewer's timezone, as `App\Support\Carbon` showed it: the offset of the zone
/// `SetTimezone` chose, and the zone's abbreviation at that moment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalMoment {
    /// `2027-09-12T18:00:00+02:00`.
    pub iso: String,
    /// `CEST`.
    pub zone: String,
}

impl LocalMoment {
    /// A timezone the zone database doesn't know shows the moment in UTC.
    pub fn of(timestamp: Timestamp) -> Self {
        let zone = TimeZone::get(&crate::localization::timezone()).unwrap_or(TimeZone::UTC);
        let local = timestamp.to_zoned_datetime(zone);

        Self {
            iso: local.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string(),
            zone: local.strftime("%Z").to_string(),
        }
    }
}
