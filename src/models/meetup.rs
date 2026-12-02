use laravel::auth::policy;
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
    pub matrix_group: Option<String>,
    pub community: Option<String>,
    pub intro: Option<String>,
    pub nostr: Option<String>,
    pub nostr_status: Option<String>,
    pub simplex: Option<String>,
    pub signal: Option<String>,
    #[default]
    pub visible_on_map: bool,
    #[default]
    pub is_active: bool,
    pub last_event_at: Option<Timestamp>,
    /// A snapshot of the master data, written and restored only by console commands.
    pub restore_point: Option<serde_json::Value>,
    #[default]
    pub rsvp_enabled: bool,
    #[default]
    pub attendees_public: bool,
    /// The NIP-52 address `31923:<pubkey>:<d>` once the PHP app has published the meetup.
    pub nostr_coordinate: Option<String>,
    #[default]
    pub nostr_publishing_enabled: bool,
    pub nostr_payload_hash: Option<String>,
    #[default]
    pub nostr_publish_attempts: i16,
    pub nostr_publish_failed_hash: Option<String>,
    pub created_by: Option<i64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "created_by")]
    pub creator: BelongsTo<Option<User>>,
    #[belongs_to]
    pub city: BelongsTo<City>,
    #[has_many]
    pub meetup_events: HasMany<MeetupEvent>,
    #[belongs_to_many]
    pub users: BelongsToMany<User, MeetupUser>,
    #[belongs_to_many(filter = MeetupUser::is_leader.eq(true))]
    pub leaders: BelongsToMany<User, MeetupUser>,
    /// Spatie's `getFirstMedia('logo')`: the single-file `logo` collection, lowest `order_column` first.
    #[morph_one(Media::model, oldest_of_many = Media::order_column, filter = Media::collection_name.eq("logo"))]
    pub logo: MorphOne<Option<Media>>,
}

impl Meetup {
    /// Whether the user has the meetup in "Meine Meetups", as leader or member.
    pub async fn has_member(&self, user: &User) -> laravel::Result<bool> {
        self.users().query().filter(User::id.eq(user.id)).exists().await
    }

    pub async fn is_leader(&self, user: &User) -> laravel::Result<bool> {
        self.leaders().query().filter(User::id.eq(user.id)).exists().await
    }

    /// The creator or a leader: a tie to this meetup that the global roles do not grant.
    async fn has_local_claim(&self, user: &User) -> laravel::Result<bool> {
        Ok(self.created_by == Some(user.id) || self.is_leader(user).await?)
    }
}

#[join_row(table = "meetup_user")]
pub struct MeetupUser {
    #[default]
    pub is_leader: bool,
}

/// Creators and leaders edit their meetup; meetup stewards and super admins edit every meetup.
pub struct MeetupPolicy;

#[policy]
impl MeetupPolicy {
    pub fn view_any(_: &User) -> bool {
        true
    }

    pub async fn view(user: &User, meetup: &Meetup) -> laravel::Result<bool> {
        user.owns(meetup.created_by).await
    }

    pub async fn view_mine(user: &User, meetup: &Meetup) -> laravel::Result<bool> {
        Ok(user.owns(meetup.created_by).await? || meetup.has_member(user).await?)
    }

    pub fn create(_: &User) -> bool {
        true
    }

    pub fn add_to_mine(_: &User, _: &Meetup) -> bool {
        true
    }

    pub fn remove_from_mine(_: &User, _: &Meetup) -> bool {
        true
    }

    pub async fn update(user: &User, meetup: &Meetup) -> laravel::Result<bool> {
        Self::manages(user, meetup).await
    }

    pub async fn manage_leaders(user: &User, meetup: &Meetup) -> laravel::Result<bool> {
        Self::manages(user, meetup).await
    }

    /// Someone authorized only through a global role may not appoint themselves: the leader row
    /// would outlive the role.
    pub async fn appoint_leader(user: &User, meetup: &Meetup, target: &User) -> laravel::Result<bool> {
        if !Self::manages(user, meetup).await? {
            return Ok(false);
        }

        Ok(target.id != user.id || meetup.has_local_claim(user).await?)
    }
}

impl MeetupPolicy {
    async fn manages(user: &User, meetup: &Meetup) -> laravel::Result<bool> {
        Ok(user.owns(meetup.created_by).await? || meetup.is_leader(user).await? || user.manages_all_meetups().await?)
    }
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
