use std::sync::Arc;

use laravel::auth::{Authenticatable, RememberToken};
use laravel::hash::PasswordHash;
use laravel::model::{Faker, IntoCreate, MorphToMany, create, factory, model};
use laravel::time::Timestamp;

use crate::ciphersweet::CipherSweet;
use crate::models::{Permission, PermissionAssignment, Role, RoleAssignment};
use crate::php;

/// The names of a user's roles, read once per request: a list page asks a policy for every row.
#[laravel::once]
async fn role_names(user_id: i64) -> laravel::Result<Arc<Vec<String>>> {
    let Some(user) = User::query().with(User::roles).find(user_id).await? else {
        return Ok(Arc::default());
    };

    Ok(Arc::new(user.roles.iter().map(|role| role.name.clone()).collect()))
}

/// A row of the PHP app's `users` table, which most users fill through Nostr or LNURL login.
#[model(morph = "App\\Models\\User")]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    pub name: String,
    /// A CipherSweet ciphertext; [`User::public_key_plaintext`] decrypts it.
    #[serde(skip)]
    pub public_key: Option<String>,
    /// A CipherSweet ciphertext; [`User::email_address`] decrypts it.
    #[serde(skip)]
    pub email: Option<String>,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: Option<PasswordHash>,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub current_team_id: Option<i64>,
    pub profile_photo_path: Option<String>,
    #[default]
    pub is_lecturer: bool,
    #[serde(skip)]
    pub two_factor_secret: Option<String>,
    #[serde(skip)]
    pub two_factor_recovery_codes: Option<String>,
    pub two_factor_confirmed_at: Option<Timestamp>,
    #[default]
    pub timezone: String,
    #[default]
    pub reputation: i32,
    pub nostr: Option<String>,
    pub change: Option<String>,
    pub change_time: Option<Timestamp>,
    pub lang_country: Option<String>,
    pub meetup_privacy_hint_dismissed_at: Option<Timestamp>,
    pub lightning_retired_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[morph_to_many(RoleAssignment::model)]
    pub roles: MorphToMany<Role>,
    #[morph_to_many(PermissionAssignment::model)]
    pub permissions: MorphToMany<Permission>,
}

impl User {
    /// The plaintext of the encrypted `email` column. The key is only needed for a user who has one.
    pub async fn email_address(&self) -> laravel::Result<Option<String>> {
        Self::decrypt("email", self.email.as_deref()).await
    }

    /// The plaintext of the encrypted `public_key` column, the LNURL login's linking key.
    pub async fn public_key_plaintext(&self) -> laravel::Result<Option<String>> {
        Self::decrypt("public_key", self.public_key.as_deref()).await
    }

    /// Spatie's `hasRole` for one role name, regardless of guard.
    pub async fn has_role(&self, role: &str) -> laravel::Result<bool> {
        self.has_any_role(&[role]).await
    }

    pub async fn has_any_role(&self, roles: &[&str]) -> laravel::Result<bool> {
        let held = role_names(self.id).await?;

        Ok(roles.iter().any(|role| held.iter().any(|name| name == role)))
    }

    /// The PHP policies' `owns`: the record's creator (`created_by`) or a super admin.
    pub async fn owns(&self, created_by: Option<i64>) -> laravel::Result<bool> {
        Ok(created_by == Some(self.id) || self.has_role(Role::SUPER_ADMIN).await?)
    }

    pub async fn manages_all_meetups(&self) -> laravel::Result<bool> {
        self.has_any_role(&[Role::MEETUP_STEWARD, Role::SUPER_ADMIN]).await
    }

    pub async fn manages_all_cities(&self) -> laravel::Result<bool> {
        self.has_any_role(&[Role::CITY_STEWARD, Role::SUPER_ADMIN]).await
    }

    /// Jetstream's `profile_photo_url`: the uploaded photo, or an ui-avatars.com image of the initials.
    pub async fn profile_photo_url(&self) -> laravel::Result<String> {
        if let Some(path) = self.profile_photo_path.as_deref().filter(|path| !path.is_empty()) {
            return crate::http::url::public_storage(path).await;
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

    async fn decrypt(field: &str, ciphertext: Option<&str>) -> laravel::Result<Option<String>> {
        let Some(ciphertext) = ciphertext else {
            return Ok(None);
        };

        let ciphersweet = laravel::resolve::<CipherSweet>().await?;
        Ok(Some(ciphersweet.field("users", field).decrypt(ciphertext)?))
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
