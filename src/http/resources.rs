//! Eloquent's `toArray()` of the models the PHP API nests in its responses.

mod city;
mod course;
mod course_event;
mod lecturer;
mod meetup;
mod meetup_event;

use serde::Serialize;
use serde_json::Value;

pub use city::CityResource;
pub use course::CourseResource;
pub use course_event::CourseEventResource;
pub use lecturer::LecturerResource;
pub use meetup::MeetupResource;
pub use meetup_event::{MeetupEventResource, TagResource};

use crate::models::Media;
use crate::php;

/// A spatie/laravel-medialibrary row as Eloquent serializes it, with the `original_url` and
/// `preview_url` it appends.
#[derive(Serialize)]
pub struct MediaResource {
    id: i64,
    model_type: String,
    model_id: i64,
    uuid: Option<String>,
    collection_name: String,
    name: String,
    file_name: String,
    mime_type: Option<String>,
    disk: String,
    conversions_disk: Option<String>,
    size: i64,
    manipulations: Value,
    custom_properties: Value,
    generated_conversions: Value,
    responsive_images: Value,
    order_column: Option<i32>,
    created_at: Option<String>,
    updated_at: Option<String>,
    original_url: String,
    preview_url: String,
}

impl MediaResource {
    pub async fn new(media: &Media) -> laravel::Result<Self> {
        let preview_url = if media.has_generated_conversion("preview") {
            media.conversion_url("preview").await?
        } else {
            String::new()
        };

        Ok(Self {
            id: media.id,
            model_type: media.model_type.to_string(),
            model_id: media.model_id,
            uuid: media.uuid.map(|uuid| uuid.to_string()),
            collection_name: media.collection_name.clone(),
            name: media.name.clone(),
            file_name: media.file_name.clone(),
            mime_type: media.mime_type.clone(),
            disk: media.disk.clone(),
            conversions_disk: media.conversions_disk.clone(),
            size: media.size,
            manipulations: php::json::array_cast(&media.manipulations),
            custom_properties: php::json::array_cast(&media.custom_properties),
            generated_conversions: php::json::array_cast(&media.generated_conversions),
            responsive_images: php::json::array_cast(&media.responsive_images),
            order_column: media.order_column,
            created_at: media.created_at.as_ref().map(php::date::json),
            updated_at: media.updated_at.as_ref().map(php::date::json),
            original_url: media.url().await?,
            preview_url,
        })
    }

    pub async fn collection(media: &[Media]) -> laravel::Result<Vec<Self>> {
        let mut resources = Vec::with_capacity(media.len());
        for item in media {
            resources.push(Self::new(item).await?);
        }

        Ok(resources)
    }
}

/// Spatie's `getFirstMediaUrl($collection, $conversion)` for the lecturer and course collections,
/// whose fallback is the EINUNDZWANZIG logo.
pub async fn first_media_url(media: &[Media], collection: &str, conversion: &str) -> laravel::Result<String> {
    match Media::first_of(media, collection) {
        Some(media) => media.conversion_url_or_original(conversion).await,
        None => Ok(crate::http::url::to("img/einundzwanzig.png")),
    }
}
