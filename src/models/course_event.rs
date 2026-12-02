use laravel::auth::policy;
use laravel::model::{BelongsTo, Faker, IntoCreate, MorphToMany, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::{Timestamp, ToSpan};

use crate::models::{City, Course, Tag, Tagging, User};

#[model(morph = "App\\Models\\CourseEvent")]
pub struct CourseEvent {
    pub id: i64,
    pub course_id: i64,
    pub city_id: Option<i64>,
    pub from: Timestamp,
    pub to: Timestamp,
    pub link: String,
    pub location: Option<String>,
    pub nostr_status: Option<String>,
    pub osm_type: Option<String>,
    pub osm_id: Option<i64>,
    pub osm_name: Option<String>,
    pub osm_address: Option<String>,
    pub osm_lat: Option<Decimal>,
    pub osm_lon: Option<Decimal>,
    pub created_by: Option<i64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "created_by")]
    pub creator: BelongsTo<Option<User>>,
    #[belongs_to]
    pub course: BelongsTo<Course>,
    #[belongs_to]
    pub city: BelongsTo<Option<City>>,
    #[morph_to_many(Tagging::taggable)]
    pub tags: MorphToMany<Tag>,
}

pub struct CourseEventPolicy;

#[policy]
impl CourseEventPolicy {
    pub fn view_any(_: &User) -> bool {
        true
    }

    pub async fn view(user: &User, event: &CourseEvent) -> laravel::Result<bool> {
        user.owns(event.created_by).await
    }

    pub fn create(_: &User) -> bool {
        true
    }

    pub async fn create_for_course(user: &User, course: &Course) -> laravel::Result<bool> {
        user.owns(course.created_by).await
    }

    pub async fn update(user: &User, event: &CourseEvent) -> laravel::Result<bool> {
        user.owns(event.created_by).await
    }
}

#[factory(CourseEvent)]
pub struct CourseEventFactory;

impl CourseEventFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<CourseEvent> {
        let from = fake.future(30.days());

        create!(CourseEvent {
            course: Course::factory(),
            from,
            to: from + 2.hours(),
            link: fake.url(),
        })
    }
}
