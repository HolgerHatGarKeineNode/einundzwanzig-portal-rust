use laravel::db::Json;
use laravel::model::{BelongsTo, BelongsToMany, Faker, IntoCreate, MorphOne, MorphToMany, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Episode, Lecturer, Media, Tag, Tagging, User};

#[model(table = "libraries")]
pub struct Library {
    pub id: i64,
    pub name: String,
    #[default]
    pub is_public: bool,
    #[default]
    pub language_codes: Json<Vec<String>>,
    pub parent_id: Option<i64>,
    pub created_by: Option<i64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "created_by")]
    pub creator: BelongsTo<Option<User>>,
    #[belongs_to(foreign_key = "parent_id")]
    pub parent: BelongsTo<Option<Library>>,
}

/// An article, book, video or podcast episode in the library. `type` stays a string: the PHP app
/// has no enum for it, and the rows hold values such as `markdown_article_extern` and `bindle`.
#[model(morph = "App\\Models\\LibraryItem")]
pub struct LibraryItem {
    pub id: i64,
    pub lecturer_id: i64,
    pub episode_id: Option<i64>,
    pub order_column: i32,
    pub name: String,
    #[column("type")]
    pub kind: String,
    pub language_code: String,
    pub value: Option<String>,
    pub slug: Option<String>,
    pub subtitle: Option<String>,
    pub excerpt: Option<String>,
    pub main_image_caption: Option<String>,
    pub read_time: Option<String>,
    #[default]
    pub approved: bool,
    #[default]
    pub news: bool,
    #[default]
    pub tweet: bool,
    pub nostr_status: Option<String>,
    pub value_to_be_paid: Option<String>,
    pub sats: Option<i64>,
    pub created_by: Option<i64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "created_by")]
    pub creator: BelongsTo<Option<User>>,
    #[belongs_to]
    pub lecturer: BelongsTo<Lecturer>,
    #[belongs_to]
    pub episode: BelongsTo<Option<Episode>>,
    #[belongs_to_many]
    pub libraries: BelongsToMany<Library>,
    #[morph_to_many(Tagging::taggable)]
    pub tags: MorphToMany<Tag>,
    #[morph_one(Media::model, oldest_of_many = Media::order_column, filter = Media::collection_name.eq("main"))]
    pub main_image: MorphOne<Option<Media>>,
    #[morph_one(Media::model, oldest_of_many = Media::order_column, filter = Media::collection_name.eq("single_file"))]
    pub single_file: MorphOne<Option<Media>>,
}

#[factory(Library)]
pub struct LibraryFactory;

impl LibraryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Library> {
        create!(Library { name: fake.words(2) })
    }
}

#[factory(LibraryItem)]
pub struct LibraryItemFactory;

impl LibraryItemFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<LibraryItem> {
        create!(LibraryItem {
            lecturer: Lecturer::factory(),
            order_column: fake.number(1..=1000),
            name: fake.sentence(),
            kind: "markdown_article",
            language_code: "de",
            slug: fake.unique().slug(),
        })
    }
}
