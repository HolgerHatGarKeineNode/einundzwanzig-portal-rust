use std::collections::HashMap;
use std::f64::consts::PI;
use std::sync::LazyLock;

use serde::Deserialize;

use crate::php;

/// Zones whose zone.tab point lies far from the country they would otherwise win for.
const EXCLAVE_ZONES: [&str; 2] = ["Europe/Busingen", "Africa/Ceuta"];

const EARTH_RADIUS_KM: f64 = 6371.0088;

/// zone.tab as the PHP app's bundled timezonedb 2026.6 reports it, so both pick the same nearest zone.
/// Stands in for a country-to-zone lookup, which Jiff and the framework lack (time.md); recheck the
/// snapshot against PHP's tzdb at P7.
static ZONES: LazyLock<Zones> =
    LazyLock::new(|| serde_json::from_str(include_str!("zones.json")).expect("the bundled zone table is valid JSON"));

#[derive(Deserialize)]
struct Zones {
    zones: HashMap<String, Vec<(String, f64, f64)>>,
}

/// The IANA zone for a position: the country's only zone, or the one whose zone.tab point is nearest.
///
/// `None` means the zone cannot be determined, and then no `start_tzid` is published at all.
pub fn for_location(country_code: Option<&str>, position: Option<(f64, f64)>) -> Option<&'static str> {
    let candidates = candidates(country_code?);

    if let [(only, _, _)] = candidates.as_slice() {
        return Some(only);
    }

    let (latitude, longitude) = position?;
    let mut nearest = None;
    let mut nearest_distance = f64::INFINITY;

    for &(identifier, zone_latitude, zone_longitude) in &candidates {
        let distance = distance_km(latitude, longitude, zone_latitude, zone_longitude);
        if distance < nearest_distance {
            nearest_distance = distance;
            nearest = Some(identifier);
        }
    }

    nearest
}

fn candidates(country_code: &str) -> Vec<(&'static str, f64, f64)> {
    let code = php::trim(country_code).to_uppercase();
    if code.len() != 2 || !code.bytes().all(|byte| byte.is_ascii_uppercase()) {
        return Vec::new();
    }

    ZONES
        .zones
        .get(&code)
        .into_iter()
        .flatten()
        .filter(|(identifier, _, _)| !EXCLAVE_ZONES.contains(&identifier.as_str()))
        .map(|(identifier, latitude, longitude)| (identifier.as_str(), *latitude, *longitude))
        .collect()
}

fn distance_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let radians = PI / 180.0;

    let a = ((lat2 - lat1) * radians / 2.0).sin().powi(2)
        + (lat1 * radians).cos() * (lat2 * radians).cos() * ((lon2 - lon1) * radians / 2.0).sin().powi(2);

    2.0 * EARTH_RADIUS_KM * a.sqrt().min(1.0).asin()
}
