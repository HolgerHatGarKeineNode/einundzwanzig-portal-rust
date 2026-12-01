use app::support::ascii;
use app::support::nostr::calendar::{self, City, Country, Meetup, MeetupEvent, Region};
use app::support::nostr::{Payload, geohash, timezone, topics};
use laravel::time::Timestamp;
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
struct Fixture {
    json: Vec<JsonVector>,
    ascii: Vec<AsciiVector>,
    topics: Vec<TopicVector>,
    geohash: Vec<GeohashVector>,
    timezone: Vec<TimezoneVector>,
    events: Vec<EventVector>,
}

#[derive(Deserialize)]
struct JsonVector {
    input: String,
    json: String,
}

#[derive(Deserialize)]
struct AsciiVector {
    input: String,
    ascii: String,
}

#[derive(Deserialize)]
struct TopicVector {
    city: String,
    region_name: Option<String>,
    region_code: Option<String>,
    country_code: String,
    topics: Vec<String>,
}

#[derive(Deserialize)]
struct GeohashVector {
    lat: f64,
    lon: f64,
    geohash: String,
}

#[derive(Deserialize)]
struct TimezoneVector {
    country_code: Option<String>,
    lat: Option<f64>,
    lon: Option<f64>,
    timezone: Option<String>,
}

#[derive(Deserialize)]
struct EventVector {
    label: String,
    id: i64,
    meetup_name: String,
    city: CityVector,
    attributes: EventAttributes,
    pubkey: String,
    payload: String,
    fingerprint: String,
}

#[derive(Deserialize)]
struct CityVector {
    name: String,
    latitude: f64,
    longitude: f64,
    region_name: String,
    region_code: String,
    country_name: String,
    country_code: String,
}

#[derive(Deserialize)]
struct EventAttributes {
    title: Option<String>,
    description: Option<String>,
    location: Option<String>,
    osm_name: Option<String>,
    osm_lat: Option<String>,
    osm_lon: Option<String>,
    links: Option<Value>,
    link: Option<String>,
    start: String,
    end: Option<String>,
    cancelled_at: Option<String>,
}

fn fixture() -> Fixture {
    serde_json::from_str(include_str!("fixtures/nostr_calendar_vectors.json")).unwrap()
}

fn city(name: &str, region: Option<Region>, country_code: &str) -> City {
    City {
        name: name.to_owned(),
        latitude: 0.0,
        longitude: 0.0,
        region,
        country: Country {
            name: "C".to_owned(),
            code: country_code.to_owned(),
        },
    }
}

fn unix(utc: &str) -> i64 {
    format!("{}Z", utc.replace(' ', "T"))
        .parse::<Timestamp>()
        .unwrap()
        .as_second()
}

#[test]
fn nostr_payload_json_matches_php_json_encode() {
    for vector in fixture().json {
        let payload = Payload {
            kind: 31923,
            tags: vec![vec!["t".to_owned(), vector.input.clone()]],
            content: vector.input.clone(),
        };

        assert_eq!(payload.to_json(), vector.json, "input {:?}", vector.input);
    }
}

#[test]
fn ascii_fold_matches_php_str_ascii() {
    for vector in fixture().ascii {
        assert_eq!(ascii::fold(&vector.input), vector.ascii, "input {:?}", vector.input);
    }
}

#[test]
fn nostr_topic_tags_match_php() {
    for vector in fixture().topics {
        let region = (vector.region_name.is_some() || vector.region_code.is_some()).then(|| Region {
            name: vector.region_name.clone().unwrap_or_default(),
            code: vector.region_code.clone().unwrap_or_default(),
        });

        assert_eq!(
            topics::topic_tags(&city(&vector.city, region, &vector.country_code)),
            vector.topics,
            "city {:?}",
            vector.city
        );
    }
}

#[test]
fn nostr_geohash_matches_php() {
    for vector in fixture().geohash {
        assert_eq!(geohash::encode(vector.lat, vector.lon, 5), vector.geohash);
    }
}

#[test]
fn nostr_start_timezone_matches_php() {
    for vector in fixture().timezone {
        let position = vector.lat.zip(vector.lon);

        assert_eq!(
            timezone::for_location(vector.country_code.as_deref(), position),
            vector.timezone.as_deref(),
            "{:?} at {position:?}",
            vector.country_code
        );
    }
}

#[test]
fn nostr_meetup_event_payload_and_fingerprint_match_php() {
    for vector in fixture().events {
        let attributes = &vector.attributes;
        let meetup = Meetup {
            id: 7,
            name: vector.meetup_name.clone(),
            intro: None,
            webpage: None,
            telegram_link: None,
            twitter_username: None,
            nostr: None,
            city: City {
                name: vector.city.name.clone(),
                latitude: vector.city.latitude,
                longitude: vector.city.longitude,
                region: Some(Region {
                    name: vector.city.region_name.clone(),
                    code: vector.city.region_code.clone(),
                }),
                country: Country {
                    name: vector.city.country_name.clone(),
                    code: vector.city.country_code.clone(),
                },
            },
        };
        let event = MeetupEvent {
            id: vector.id,
            title: attributes.title.clone(),
            description: attributes.description.clone(),
            start: unix(&attributes.start),
            end: attributes.end.as_deref().map(unix),
            is_cancelled: attributes.cancelled_at.is_some(),
            location: attributes.location.clone(),
            osm_name: attributes.osm_name.clone(),
            osm_position: attributes
                .osm_lat
                .as_deref()
                .zip(attributes.osm_lon.as_deref())
                .map(|(lat, lon)| (lat.parse().unwrap(), lon.parse().unwrap())),
            links: calendar::link_urls(attributes.links.as_ref(), attributes.link.as_deref()).unwrap(),
        };

        let payload = calendar::meetup_event_payload(&event, &meetup, &vector.pubkey);

        assert_eq!(payload.to_json(), vector.payload, "{}", vector.label);
        assert_eq!(payload.fingerprint(), vector.fingerprint, "{}", vector.label);
    }
}

#[test]
fn nostr_meetup_calendar_lists_only_time_based_event_coordinates() {
    let meetup = Meetup {
        id: 7,
        name: "Einundzwanzig 0".to_owned(),
        intro: None,
        webpage: Some("0".to_owned()),
        telegram_link: Some("https://t.me/x".to_owned()),
        twitter_username: Some("x21".to_owned()),
        nostr: Some("nsec1nope".to_owned()),
        city: city("Berlin", None, "DE"),
    };
    let coordinates = [
        "31923:ab:meetup-event-1".to_owned(),
        "31922:ab:meetup-event-2".to_owned(),
    ];

    let payload = calendar::meetup_payload(&meetup, &coordinates);

    assert_eq!(
        payload.to_json(),
        r#"[31924,[["d","meetup-7"],["title","Einundzwanzig 0"],["location","Berlin, C"],["g","s0000"],["t","bitcoin"],["t","meetup"],["t","berlin"],["t","de"],["r","https://t.me/x"],["r","https://twitter.com/x21"],["a","31923:ab:meetup-event-1"]],""]"#
    );
}

#[test]
fn nostr_link_list_refuses_values_it_cannot_cast_like_php() {
    let floats: Value = serde_json::from_str(r#"[{"url": 1.5}]"#).unwrap();
    let object: Value = serde_json::from_str(r#"{"a": {"url": "https://a.example"}}"#).unwrap();
    let scalars: Value =
        serde_json::from_str(r#"[{"url": 21}, true, false, null, ["x"], {"label": "no url"}]"#).unwrap();

    assert!(calendar::link_urls(Some(&floats), None).is_err());
    assert!(calendar::link_urls(Some(&object), None).is_err());
    assert_eq!(calendar::link_urls(Some(&scalars), None).unwrap(), ["21", "1"]);
    assert_eq!(
        calendar::link_urls(None, Some(" https://legacy.example ")).unwrap(),
        ["https://legacy.example"]
    );
    assert_eq!(
        calendar::link_urls(Some(&Value::Array(Vec::new())), Some("https://legacy.example")).unwrap(),
        Vec::<String>::new()
    );
}
