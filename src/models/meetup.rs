use laravel::model::{
    BelongsTo, BelongsToMany, Faker, HasMany, IntoCreate, MorphOne, create, factory, join_row, model,
};
use laravel::time::Timestamp;

use crate::models::{City, Media, MeetupEvent, User};

#[model(morph = "App\\Models\\Meetup")]
pub struct Meetup {
    pub id: i64,
    pub city_id: i64,
    pub name: String,
    /// Nullable in the schema but always filled on create; a NULL fails loudly here, as PHP's
    /// `route()` does for the meetup's links.
    pub slug: String,
    pub telegram_link: Option<String>,
    pub webpage: Option<String>,
    pub twitter_username: Option<String>,
    /// Map placement from the former GitHub-hosted meetup list: `top`, `left`, and `state`.
    pub github_data: Option<serde_json::Value>,
    pub intro: Option<String>,
    pub nostr: Option<String>,
    pub simplex: Option<String>,
    pub signal: Option<String>,
    /// The NIP-52 address `31923:<pubkey>:<d>` once the PHP app has published the meetup.
    pub nostr_coordinate: Option<String>,
    pub nostr_payload_hash: Option<String>,
    #[default]
    pub visible_on_map: bool,
    #[default]
    pub rsvp_enabled: bool,
    #[default]
    pub attendees_public: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub city: BelongsTo<City>,
    #[has_many]
    pub meetup_events: HasMany<MeetupEvent>,
    #[belongs_to_many]
    pub users: BelongsToMany<User, MeetupUser>,
    /// Spatie's `getFirstMedia('logo')`: the single-file `logo` collection, lowest `order_column` first.
    #[morph_one(Media::model, oldest_of_many = Media::order_column, filter = Media::collection_name.eq("logo"))]
    pub logo: MorphOne<Option<Media>>,
}

#[join_row(table = "meetup_user")]
pub struct MeetupUser {
    #[default]
    pub is_leader: bool,
}

#[factory(Meetup)]
pub struct MeetupFactory;

impl MeetupFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Meetup> {
        create!(Meetup {
            city: City::factory(),
            name: fake.unique().company(),
            slug: fake.unique().slug(),
        })
    }
}
