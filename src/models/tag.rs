use std::collections::BTreeMap;

use laravel::db::Json;
use laravel::model::{BelongsTo, Faker, IntoCreate, MorphKey, create, factory, join_row, model, morph};
use laravel::time::Timestamp;

use crate::models::{Course, CourseEvent, Episode, LibraryItem, MeetupEvent, SelfHostedService, User};

/// The models that use spatie/laravel-tags' `HasTags` in the PHP app.
#[morph]
pub enum Taggable {
    Course(Course),
    CourseEvent(CourseEvent),
    Episode(Episode),
    LibraryItem(LibraryItem),
    MeetupEvent(MeetupEvent),
    SelfHostedService(SelfHostedService),
}

#[join_row(table = "taggables")]
pub struct Tagging {
    pub taggable: MorphKey<Taggable>,
}

/// A spatie/laravel-tags tag; `name`, `slug` and `description` hold one translation per locale.
#[model]
pub struct Tag {
    pub id: i64,
    pub name: Json<BTreeMap<String, String>>,
    pub slug: Json<BTreeMap<String, String>>,
    #[column("type")]
    pub kind: Option<String>,
    pub order_column: Option<i32>,
    #[default]
    pub icon: String,
    pub description: Option<Json<BTreeMap<String, String>>>,
    #[default]
    pub featured: bool,
    pub approved_at: Option<Timestamp>,
    pub created_by: Option<i64>,
    pub source_locale: Option<String>,
    #[default]
    pub is_commitment: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "created_by")]
    pub creator: BelongsTo<Option<User>>,
}

#[factory(Tag)]
pub struct TagFactory;

impl TagFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Tag> {
        let name = fake.unique().word();
        let slug = Json(BTreeMap::from([("de".to_owned(), name.to_lowercase())]));
        let name = Json(BTreeMap::from([("de".to_owned(), name)]));

        create!(Tag { name, slug })
    }
}
