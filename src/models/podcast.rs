use laravel::model::{BelongsTo, Faker, IntoCreate, MorphToMany, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Tag, Tagging, User};

#[model]
pub struct Podcast {
    pub id: i64,
    pub guid: String,
    #[default]
    pub locked: bool,
    pub title: String,
    pub link: String,
    pub language_code: String,
    /// The feed metadata the PHP importer fetched from the Podcast Index.
    pub data: Option<serde_json::Value>,
    pub created_by: Option<i64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "created_by")]
    pub creator: BelongsTo<Option<User>>,
}

#[model(morph = "App\\Models\\Episode")]
pub struct Episode {
    pub id: i64,
    pub guid: String,
    pub podcast_id: i64,
    /// The episode metadata the PHP importer fetched from the Podcast Index.
    pub data: serde_json::Value,
    pub created_by: Option<i64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "created_by")]
    pub creator: BelongsTo<Option<User>>,
    #[belongs_to]
    pub podcast: BelongsTo<Podcast>,
    #[morph_to_many(Tagging::taggable)]
    pub tags: MorphToMany<Tag>,
}

#[factory(Podcast)]
pub struct PodcastFactory;

impl PodcastFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Podcast> {
        create!(Podcast {
            guid: fake.uuid().to_string(),
            title: fake.sentence(),
            link: fake.url(),
            language_code: "de",
        })
    }
}

#[factory(Episode)]
pub struct EpisodeFactory;

impl EpisodeFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Episode> {
        create!(Episode {
            guid: fake.uuid().to_string(),
            podcast: Podcast::factory(),
            data: serde_json::json!({ "title": fake.sentence() }),
        })
    }
}
