use std::collections::BTreeMap;

use laravel::db::Json;
use laravel::model::{BelongsTo, Faker, IntoCreate, MorphKey, create, factory, join_row, model, morph};
use laravel::time::Timestamp;

use crate::config::localization::Localization;
use crate::localization::LOCALES;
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

impl Tag {
    /// The PHP app's `Tag::displayLocale`: the requested locale, the fallback locale, the portal's
    /// locales, then any other the tag has, whichever first holds a name that isn't blank.
    pub fn display_locale(&self, locale: &str) -> Option<&str> {
        first_filled_locale(&self.name.0, locale)
    }

    pub fn display_name(&self, locale: &str) -> &str {
        self.display_locale(locale)
            .and_then(|locale| self.name.get(locale))
            .map_or("", String::as_str)
    }

    /// `Tag::displayDescriptionLocale`: the same chain as `display_locale`, but over the
    /// descriptions, which drift apart from the names; `None` for a tag without any.
    pub fn display_description_locale(&self, locale: &str) -> Option<&str> {
        first_filled_locale(&self.description.as_ref()?.0, locale)
    }

    /// `Tag::displayDescription`: empty only when the tag has a description in no locale.
    pub fn display_description(&self, locale: &str) -> &str {
        self.display_description_locale(locale)
            .zip(self.description.as_ref())
            .and_then(|(locale, descriptions)| descriptions.get(locale))
            .map_or("", String::as_str)
    }
}

/// The requested locale, the fallback locale, the portal's locales, then any other the map has,
/// whichever first holds a text that isn't blank.
fn first_filled_locale<'a>(texts: &'a BTreeMap<String, String>, locale: &str) -> Option<&'a str> {
    let fallback = laravel::config().section::<Localization>().fallback_locale.clone();

    [locale, fallback.as_str()]
        .into_iter()
        .chain(LOCALES)
        .chain(texts.keys().map(String::as_str))
        .find_map(|candidate| {
            texts
                .get_key_value(candidate)
                .filter(|(_, text)| !crate::php::trim(text).is_empty())
                .map(|(key, _)| key.as_str())
        })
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
