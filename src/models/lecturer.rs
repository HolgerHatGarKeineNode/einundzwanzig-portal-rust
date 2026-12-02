use laravel::auth::policy;
use laravel::model::{
    BelongsTo, Faker, HasMany, HasManyThrough, IntoCreate, MorphMany, MorphOne, create, factory, model,
};
use laravel::time::Timestamp;

use crate::models::{Course, CourseEvent, Media, User};

#[model(morph = "App\\Models\\Lecturer")]
pub struct Lecturer {
    pub id: i64,
    pub name: String,
    pub slug: String,
    #[default]
    pub active: bool,
    pub subtitle: Option<String>,
    pub intro: Option<String>,
    pub description: Option<String>,
    pub twitter_username: Option<String>,
    pub website: Option<String>,
    pub lightning_address: Option<String>,
    pub lnurl: Option<String>,
    pub node_id: Option<String>,
    pub nostr: Option<String>,
    pub paynym: Option<String>,
    pub created_by: Option<i64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "created_by")]
    pub creator: BelongsTo<Option<User>>,
    #[morph_one(Media::model, oldest_of_many = Media::order_column, filter = Media::collection_name.eq("avatar"))]
    pub avatar: MorphOne<Option<Media>>,
    /// Every media row of the lecturer, which the PHP API serializes as its `media` relation.
    #[morph_many(Media::model)]
    pub media: MorphMany<Media>,
    #[has_many]
    pub courses: HasMany<Course>,
    #[has_many_through(Lecturer::courses, Course::course_events)]
    pub course_events: HasManyThrough<CourseEvent>,
}

pub struct LecturerPolicy;

#[policy]
impl LecturerPolicy {
    pub fn view_any(_: &User) -> bool {
        true
    }

    pub async fn view(user: &User, lecturer: &Lecturer) -> laravel::Result<bool> {
        user.owns(lecturer.created_by).await
    }

    pub fn create(_: &User) -> bool {
        true
    }

    pub async fn update(user: &User, lecturer: &Lecturer) -> laravel::Result<bool> {
        user.owns(lecturer.created_by).await
    }
}

#[factory(Lecturer)]
pub struct LecturerFactory;

impl LecturerFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Lecturer> {
        create!(Lecturer {
            name: fake.name(),
            slug: fake.unique().slug(),
        })
    }
}
