use laravel::auth::policy;
use laravel::model::{
    BelongsTo, Changes, Draft, Faker, HasMany, HasManyThrough, Hooks, IntoCreate, MorphMany, MorphOne, create, factory,
    model,
};
use laravel::time::Timestamp;

use crate::models::{Course, CourseEvent, Media, User};

#[model(morph = "App\\Models\\Lecturer", hooks)]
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

/// The PHP app's saving listeners: `NormalizesText` (`name` and `subtitle` labels, `intro` and
/// `description` prose, only `name` kept when empty) and, on create, `HasSlug`, which never
/// regenerates the slug afterwards.
impl Hooks for Lecturer {
    async fn creating(lecturer: &mut Draft<Self>) -> laravel::Result<()> {
        if let Some(name) = lecturer.get(Lecturer::name) {
            let name = crate::php::label(name);
            lecturer.set(Lecturer::name, name);
        }
        if let Some(subtitle) = lecturer.get(Lecturer::subtitle).cloned() {
            lecturer.set(Lecturer::subtitle, label(subtitle));
        }
        if let Some(intro) = lecturer.get(Lecturer::intro).cloned() {
            lecturer.set(Lecturer::intro, crate::php::prose(intro));
        }
        if let Some(description) = lecturer.get(Lecturer::description).cloned() {
            lecturer.set(Lecturer::description, crate::php::prose(description));
        }
        if lecturer.get(Lecturer::slug).is_none() {
            let name = lecturer.get(Lecturer::name).cloned().unwrap_or_default();
            let slug = crate::php::slug::unique(&name, |slug| async move {
                Lecturer::query().filter(Lecturer::slug.eq(slug)).exists().await
            })
            .await?;
            lecturer.set(Lecturer::slug, slug);
        }

        Ok(())
    }

    async fn updating(&mut self, _: &Changes<Self>) -> laravel::Result<()> {
        self.name = crate::php::label(&self.name);
        self.subtitle = label(self.subtitle.take());
        self.intro = crate::php::prose(self.intro.take());
        self.description = crate::php::prose(self.description.take());

        Ok(())
    }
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

/// `TextNormalizer::label` of a nullable field: nothing left is `null`.
fn label(text: Option<String>) -> Option<String> {
    text.map(|text| crate::php::label(&text))
        .filter(|text| !text.is_empty())
}
