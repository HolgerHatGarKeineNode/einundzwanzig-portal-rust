//! spatie/laravel-medialibrary as the PHP app uses it for logos and avatars: an upload becomes a
//! media row of a single-file collection, its file on the `public` disk under `<id>/<file_name>`,
//! and two square JPEG conversions under `<id>/conversions/`: `preview` right away, `thumb` queued.

use laravel::http::UploadedFile;
use laravel::model::{MorphType, create, update};
use laravel::queue::{Queueable, job};
use laravel::storage;
use serde_json::{Value, json};

use crate::images::Manipulation;
use crate::models::{Media, MediaOwner};

const DISK: &str = "public";
/// `addMediaConversion('preview')->fit(Fit::Crop, 300, 300)->nonQueued()`.
const PREVIEW: (&str, u32) = ("preview", 300);
/// `addMediaConversion('thumb')->fit(Fit::Crop, 130, 130)`, queued as spatie's default.
const THUMB: (&str, u32) = ("thumb", 130);

/// `addMedia($file->getRealPath())->usingName($name)->toMediaCollection($collection)` on a
/// `singleFile()` collection. The file keeps PHP's temporary name (`php` and six characters, no
/// extension), as adding by path does.
pub async fn add(
    model_type: MorphType<MediaOwner>,
    model_id: i64,
    collection: &str,
    name: &str,
    file: &UploadedFile,
) -> laravel::Result<Media> {
    let file_name = format!("php{}", laravel::str::random(6));
    let order_column = Media::query()
        .filter(Media::model_type.eq(model_type) & Media::model_id.eq(model_id))
        .max(Media::order_column)
        .await?
        .unwrap_or(0)
        + 1;

    let media = create!(Media {
        model_type,
        model_id,
        uuid: Some(laravel::str::uuid()),
        collection_name: collection,
        name,
        file_name: file_name.clone(),
        mime_type: file.content_type().map(str::to_owned),
        disk: DISK,
        conversions_disk: Some(DISK.to_owned()),
        size: i64::try_from(file.size()).unwrap_or(i64::MAX),
        manipulations: json!([]),
        custom_properties: json!([]),
        generated_conversions: json!([]),
        responsive_images: json!([]),
        order_column: Some(order_column),
    })
    .await?;

    let bytes = file.bytes().await?;
    storage::disk(DISK)?
        .put(&format!("{}/{file_name}", media.id), bytes.as_slice())
        .await?;

    let media = convert(media, &bytes, PREVIEW).await?;
    PerformConversions { media_id: media.id }.dispatch().await?;

    let others = Media::query()
        .filter(
            Media::model_type.eq(model_type)
                & Media::model_id.eq(model_id)
                & Media::collection_name.eq(collection)
                & Media::id.ne(media.id),
        )
        .get()
        .await?;
    for other in others {
        remove(other).await?;
    }

    Ok(media)
}

/// `clearMediaCollection($collection)`: every media of the collection, removed.
pub async fn clear(model_type: MorphType<MediaOwner>, model_id: i64, collection: &str) -> laravel::Result<()> {
    let media = Media::query()
        .filter(Media::model_type.eq(model_type) & Media::model_id.eq(model_id) & Media::collection_name.eq(collection))
        .get()
        .await?;
    for media in media {
        remove(media).await?;
    }

    Ok(())
}

/// Deletes a media row and its folder, conversions included.
pub async fn remove(media: Media) -> laravel::Result<()> {
    storage::disk(DISK)?.delete_directory(&media.id.to_string()).await?;
    media.delete().await?;

    Ok(())
}

/// One conversion: the image cropped to a centred square, as a JPEG, then marked as generated.
async fn convert(mut media: Media, original: &[u8], (conversion, size): (&str, u32)) -> laravel::Result<Media> {
    let manipulation = Manipulation {
        w: size.to_string(),
        h: size.to_string(),
        fit: "crop".to_owned(),
        fm: "jpg".to_owned(),
        // spatie/image's GD driver saves with quality -1, which is libjpeg's default of 75.
        q: "75".to_owned(),
        ..Manipulation::default()
    };
    let original = original.to_vec();
    let encoded = tokio::task::spawn_blocking(move || manipulation.apply(&original)).await??;
    let stem = media
        .file_name
        .rsplit_once('.')
        .map_or(media.file_name.as_str(), |(stem, _)| stem);
    storage::disk(DISK)?
        .put(
            &format!("{}/conversions/{stem}-{conversion}.jpg", media.id),
            encoded.as_slice(),
        )
        .await?;

    // `markAsConversionGenerated`: an empty JSON list becomes an object on the first entry.
    let mut generated = match &media.generated_conversions {
        Value::Object(map) => map.clone(),
        _ => serde_json::Map::new(),
    };
    generated.insert(conversion.to_owned(), Value::Bool(true));
    update!(media {
        generated_conversions: Value::Object(generated)
    })
    .await?;

    Ok(media)
}

/// spatie's `PerformConversionsJob` for the queued `thumb` conversion.
#[derive(Queueable)]
pub struct PerformConversions {
    pub media_id: i64,
}

#[job(name = "Spatie\\MediaLibrary\\Conversions\\Jobs\\PerformConversionsJob")]
impl PerformConversions {
    async fn handle(self) -> laravel::Result<()> {
        let Some(media) = Media::find(self.media_id).await? else {
            return Ok(());
        };
        let original = storage::disk(DISK)?
            .get(&format!("{}/{}", media.id, media.file_name))
            .await?;
        convert(media, &original, THUMB).await?;

        Ok(())
    }
}
