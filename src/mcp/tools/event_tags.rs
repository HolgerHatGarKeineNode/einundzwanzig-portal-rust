//! `ResolvesEventTags`: event tags by name in any of the tag languages. An unknown or ambiguous
//! name stops the whole write, and no tag is ever created on the fly.

use serde_json::Value;

use super::{Args, ToolError};
use crate::localization::LOCALES;
use crate::models::{MeetupEvent, Tag};

const EVENT_TAG_TYPE: &str = "meetup_event";

/// `resolveTagArgument`: `None` when `tags` is absent or `null`, else the tag ids or the message.
pub async fn resolve_argument(args: &Args) -> Result<Option<Result<Vec<i64>, String>>, ToolError> {
    let names = match args.get("tags") {
        None | Some(Value::Null) => return Ok(None),
        // A JSON object decodes to a PHP array as well; its values are the names.
        Some(Value::Array(names)) => names.clone(),
        Some(Value::Object(names)) => names.values().cloned().collect(),
        Some(_) => {
            return Ok(Some(Err(
                r#""tags" muss eine Liste von Tag-Namen sein, z. B. ["Vortrag", "Einsteiger"]. Die verfügbaren Namen liefert list-event-tags."#
                    .to_owned(),
            )));
        }
    };

    resolve(&names).await.map(Some)
}

async fn resolve(names: &[Value]) -> Result<Result<Vec<i64>, String>, ToolError> {
    let mut requested = Vec::with_capacity(names.len());
    for name in names {
        let Value::String(name) = name else {
            return Ok(Err(
                r#""tags" muss eine Liste von Tag-Namen (Text) sein, z. B. ["Vortrag", "Einsteiger"]. Die verfügbaren Namen liefert list-event-tags."#
                    .to_owned(),
            ));
        };
        let given = normalised(name);
        if given.is_empty() {
            return Ok(Err(
                r#"Ein leerer Eintrag in "tags" ist kein Tag. Bitte den Eintrag weglassen — oder [] senden, um alle Tags zu entfernen."#
                    .to_owned(),
            ));
        }
        let needle = given.to_lowercase();
        requested.push((given, needle));
    }

    // `selectableBy` lets every tag through while approval is off (`tags::REQUIRE_APPROVAL`).
    let candidates = Tag::query().filter(Tag::kind.eq(EVENT_TAG_TYPE)).get().await?;
    let locale = crate::tags::current_locale();
    let mut resolved: Vec<i64> = Vec::new();
    for (given, needle) in requested {
        let matches: Vec<&Tag> = candidates.iter().filter(|tag| carries_name(tag, &needle)).collect();
        match matches.as_slice() {
            [] => {
                return Ok(Err(format!(
                    "Tag \"{given}\" wurde nicht gefunden. Es wurde NICHTS geändert und es wird kein Tag neu angelegt — bitte list-event-tags aufrufen und einen der dort genannten Namen verwenden (jede der neun Sprachen wird erkannt)."
                )));
            }
            [tag] => {
                if !resolved.contains(&tag.id) {
                    resolved.push(tag.id);
                }
            }
            _ => {
                let candidates: Vec<String> = matches
                    .iter()
                    .map(|tag| format!("#{} {}", tag.id, tag.display_name(&locale)))
                    .collect();
                return Ok(Err(format!(
                    "Mehrere Tags passen zu \"{given}\": {}. Es wurde NICHTS geändert — bitte den Namen in einer Sprache angeben, in der er eindeutig ist (siehe list-event-tags).",
                    candidates.join("; ")
                )));
            }
        }
    }

    Ok(Ok(resolved))
}

/// `tagCarriesName`: the name in one of the tag languages, normalised, equals the needle.
fn carries_name(tag: &Tag, needle: &str) -> bool {
    LOCALES.iter().any(|locale| {
        tag.name
            .get(*locale)
            .is_some_and(|name| !name.is_empty() && normalised(name).to_lowercase() == needle)
    })
}

/// `trim(preg_replace('/\s+/u', ' ', $name))`.
fn normalised(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `syncTagsWithType($tags, 'meetup_event')`.
pub async fn sync(event: &MeetupEvent, tag_ids: &[i64]) -> laravel::Result<()> {
    crate::http::handlers::pages::meetup_event_forms::sync_tags(event, tag_ids).await
}
