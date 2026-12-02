use laravel::model::{Faker, IntoCreate, MorphTo, MorphType, create, factory, model, morph};
use laravel::time::Timestamp;

use crate::models::Meetup;

/// The models whose spatie/laravel-medialibrary files the Rust app reads so far.
#[morph]
pub enum MediaOwner {
    Meetup(Meetup),
}

/// A spatie/laravel-medialibrary row; files live on the `public` disk under `<id>/<file_name>`.
#[model(table = "media")]
pub struct Media {
    pub id: i64,
    pub model_type: MorphType<MediaOwner>,
    pub model_id: i64,
    pub collection_name: String,
    pub name: String,
    pub file_name: String,
    pub disk: String,
    pub size: i64,
    pub manipulations: serde_json::Value,
    pub custom_properties: serde_json::Value,
    pub generated_conversions: serde_json::Value,
    pub responsive_images: serde_json::Value,
    pub order_column: Option<i32>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[morph_to]
    pub model: MorphTo<MediaOwner>,
}

impl Media {
    pub async fn url(&self) -> laravel::Result<String> {
        laravel::storage::disk("public")?
            .url(&format!("{}/{}", self.id, self.file_name))
            .await
    }
}

#[factory(Media)]
pub struct MediaFactory;

impl MediaFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Media> {
        let file_name = format!("{}.jpg", fake.alphanumeric(32));

        create!(Media {
            model: Meetup::factory(),
            collection_name: "logo",
            name: file_name.clone(),
            file_name,
            disk: "public",
            size: 1024,
            manipulations: serde_json::json!([]),
            custom_properties: serde_json::json!([]),
            generated_conversions: serde_json::json!([]),
            responsive_images: serde_json::json!([]),
            order_column: 1,
        })
    }
}
