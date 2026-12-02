use laravel::auth::{Authenticatable, RememberToken};
use laravel::hash::PasswordHash;
use laravel::model::{BelongsToMany, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Meetup, MeetupUser};

/// A row of the PHP app's `users` table, which most users fill through Nostr or LNURL login.
#[model(morph = "App\\Models\\User")]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    pub name: String,
    /// A CipherSweet ciphertext, see [`crate::services::ciphersweet`].
    #[serde(skip)]
    pub email: Option<String>,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: Option<PasswordHash>,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub nostr: Option<String>,
    #[default]
    pub is_lecturer: bool,
    pub profile_photo_path: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to_many(filter = MeetupUser::is_leader.eq(true))]
    pub led_meetups: BelongsToMany<Meetup, MeetupUser>,
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }
}
