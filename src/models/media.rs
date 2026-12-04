use laravel::model::{Faker, IntoCreate, MorphTo, MorphType, create, factory, model, morph};
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::models::{Course, Lecturer, LibraryItem, Meetup, ProjectProposal, SelfHostedService};

/// The models that use spatie/laravel-medialibrary's `InteractsWithMedia` in the PHP app.
#[morph]
// A #[morph] variant holds the model itself, not a Box (laravel-rust docs, "Polymorphic relationships").
#[allow(clippy::large_enum_variant)]
pub enum MediaOwner {
    Course(Course),
    Lecturer(Lecturer),
    LibraryItem(LibraryItem),
    Meetup(Meetup),
    ProjectProposal(ProjectProposal),
    SelfHostedService(SelfHostedService),
}

/// A spatie/laravel-medialibrary row; files live on the `public` disk under `<id>/<file_name>`.
#[model(table = "media")]
pub struct Media {
    pub id: i64,
    pub model_type: MorphType<MediaOwner>,
    pub model_id: i64,
    pub uuid: Option<Uuid>,
    pub collection_name: String,
    pub name: String,
    pub file_name: String,
    pub mime_type: Option<String>,
    pub disk: String,
    pub conversions_disk: Option<String>,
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
        crate::http::url::public_storage(&format!("{}/{}", self.id, self.file_name)).await
    }

    /// The folder of the media's disk under `storage/app`, as `config/filesystems.php` roots them.
    pub fn disk_folder(&self) -> &str {
        match self.disk.as_str() {
            "local" => "private",
            disk => disk,
        }
    }

    /// Spatie's `getUrl($conversion)`: conversions are JPEGs under `<id>/conversions/`.
    pub async fn conversion_url(&self, conversion: &str) -> laravel::Result<String> {
        let stem = self
            .file_name
            .rsplit_once('.')
            .map_or(self.file_name.as_str(), |(stem, _)| stem);

        crate::http::url::public_storage(&format!("{}/conversions/{stem}-{conversion}.jpg", self.id)).await
    }

    /// Spatie's `hasGeneratedConversion`: PHP truthiness of the flag in `generated_conversions`.
    pub fn has_generated_conversion(&self, conversion: &str) -> bool {
        match self.generated_conversions.get(conversion) {
            Some(serde_json::Value::Bool(flag)) => *flag,
            Some(serde_json::Value::Number(number)) => number.as_f64().is_some_and(|number| number != 0.0),
            Some(serde_json::Value::String(text)) => !text.is_empty() && text != "0",
            Some(serde_json::Value::Array(list)) => !list.is_empty(),
            Some(serde_json::Value::Object(map)) => !map.is_empty(),
            Some(serde_json::Value::Null) | None => false,
        }
    }

    /// The conversion's URL once it is generated, the original's until then, as spatie's
    /// `getFirstMediaUrl($collection, $conversion)` answers for an existing media row.
    pub async fn conversion_url_or_original(&self, conversion: &str) -> laravel::Result<String> {
        if self.has_generated_conversion(conversion) {
            self.conversion_url(conversion).await
        } else {
            self.url().await
        }
    }

    /// Spatie's `getFirstMedia($collection)` over loaded media: the lowest `order_column` of the
    /// collection, the earliest loaded row on a tie, and a missing `order_column` first.
    pub fn first_of<'a>(media: &'a [Media], collection: &str) -> Option<&'a Media> {
        media
            .iter()
            .filter(|media| media.collection_name == collection)
            .min_by_key(|media| media.order_column)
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
