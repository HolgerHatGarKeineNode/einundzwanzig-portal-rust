use laravel::auth::policy;
use laravel::model::{BelongsTo, BelongsToMany, Faker, IntoCreate, MorphOne, MorphToMany, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Category, Lecturer, Media, Tag, Tagging, User};

#[model(morph = "App\\Models\\Course")]
pub struct Course {
    pub id: i64,
    pub lecturer_id: i64,
    pub name: String,
    pub description: Option<String>,
    pub nostr_status: Option<String>,
    pub created_by: Option<i64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "created_by")]
    pub creator: BelongsTo<Option<User>>,
    #[belongs_to]
    pub lecturer: BelongsTo<Lecturer>,
    #[belongs_to_many]
    pub categories: BelongsToMany<Category>,
    #[morph_to_many(Tagging::taggable)]
    pub tags: MorphToMany<Tag>,
    #[morph_one(Media::model, oldest_of_many = Media::order_column, filter = Media::collection_name.eq("logo"))]
    pub logo: MorphOne<Option<Media>>,
}

pub struct CoursePolicy;

#[policy]
impl CoursePolicy {
    pub fn view_any(_: &User) -> bool {
        true
    }

    pub async fn view(user: &User, course: &Course) -> laravel::Result<bool> {
        user.owns(course.created_by).await
    }

    pub fn create(_: &User) -> bool {
        true
    }

    pub async fn update(user: &User, course: &Course) -> laravel::Result<bool> {
        user.owns(course.created_by).await
    }
}

#[factory(Course)]
pub struct CourseFactory;

impl CourseFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Course> {
        create!(Course {
            lecturer: Lecturer::factory(),
            name: fake.sentence(),
        })
    }
}
