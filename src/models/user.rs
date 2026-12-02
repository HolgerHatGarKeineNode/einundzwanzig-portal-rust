use laravel::auth::{Authenticatable, RememberToken};
use laravel::hash::PasswordHash;
use laravel::model::{BelongsToMany, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::ciphersweet::CipherSweet;
use crate::models::{Meetup, MeetupUser};
use crate::php;

/// A row of the PHP app's `users` table, which most users fill through Nostr or LNURL login.
#[model(morph = "App\\Models\\User")]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    pub name: String,
    /// A CipherSweet ciphertext; [`User::email_address`] decrypts it.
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

impl User {
    /// The plaintext of the encrypted `email` column. The key is only needed for a user who has one.
    pub async fn email_address(&self) -> laravel::Result<Option<String>> {
        let Some(ciphertext) = self.email.as_deref() else {
            return Ok(None);
        };

        let ciphersweet = laravel::resolve::<CipherSweet>().await?;
        Ok(Some(ciphersweet.field("users", "email").decrypt(ciphertext)?))
    }

    /// Jetstream's `profile_photo_url`: the uploaded photo, or an ui-avatars.com image of the initials.
    pub async fn profile_photo_url(&self) -> laravel::Result<String> {
        if let Some(path) = self.profile_photo_path.as_deref().filter(|path| !path.is_empty()) {
            return laravel::storage::disk("public")?.url(path).await;
        }

        let initials: Vec<String> = self
            .name
            .split(' ')
            .map(|segment| segment.chars().take(1).collect())
            .collect();

        Ok(format!(
            "https://ui-avatars.com/api/?name={}&color=7F9CF5&background=EBF4FF",
            php::urlencode(php::trim(&initials.join(" ")))
        ))
    }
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
