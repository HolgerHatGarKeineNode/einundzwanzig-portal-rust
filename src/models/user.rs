use std::sync::Arc;

use laravel::auth::{Authenticatable, RememberToken};
use laravel::db;
use laravel::hash::PasswordHash;
use laravel::model::{Changes, Faker, Hooks, IntoCreate, MorphToMany, create, factory, model, update};
use laravel::time::Timestamp;

use crate::ciphersweet::CipherSweet;
use crate::models::{Permission, PermissionAssignment, PersonalAccessToken, Role, RoleAssignment};
use crate::php;

/// The names of a user's roles, read once per request: a list page asks a policy for every row.
#[laravel::once]
async fn role_names(user_id: i64) -> laravel::Result<Arc<Vec<String>>> {
    let Some(user) = User::query().with(User::roles).find(user_id).await? else {
        return Ok(Arc::default());
    };

    Ok(Arc::new(user.roles.iter().map(|role| role.name.clone()).collect()))
}

/// A name as other people may see it. A name is free text and can hold an e-mail address or a
/// key: one holding an address is not shown at all, an npub or hex public key in it is shortened.
/// `None` when nothing is left to show.
pub fn display_name(name: &str) -> Option<String> {
    let words: Vec<&str> = name.split_whitespace().collect();
    if words.is_empty() || words.iter().any(|word| is_email(word)) {
        return None;
    }
    if !words.iter().any(|word| is_public_key(word)) {
        return Some(name.trim().to_owned());
    }

    Some(
        words
            .iter()
            .map(|word| {
                if is_public_key(word) {
                    shorten(word)
                } else {
                    (*word).to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
    )
}

/// Something before the `@` and a dotted domain after it, whatever punctuation surrounds it.
fn is_email(word: &str) -> bool {
    word.split_once('@').is_some_and(|(local, domain)| {
        !local.is_empty() && domain.split('.').filter(|label| !label.is_empty()).count() >= 2
    })
}

fn is_public_key(word: &str) -> bool {
    let npub = word.starts_with("npub1") && word.len() >= 59 && word.bytes().all(|byte| byte.is_ascii_alphanumeric());
    let hex = word.len() == 64 && word.bytes().all(|byte| byte.is_ascii_hexdigit());

    npub || hex
}

/// The first nine characters and the last four: `npub1abcd…wxyz`.
fn shorten(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    let tail = &chars[chars.len().saturating_sub(4)..];

    format!(
        "{}…{}",
        chars.iter().take(9).collect::<String>(),
        tail.iter().collect::<String>()
    )
}

/// The morph type spatie's CipherSweet stores in `blind_indexes.indexable_type`.
const MORPH_TYPE: &str = "App\\Models\\User";

/// A row of the PHP app's `users` table, which most users fill through Nostr or LNURL login.
#[model(morph = "App\\Models\\User", hooks)]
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

/// Tables keyed by a plain `user_id` without a foreign key: sign-in state and badges that belong to
/// the account and nothing else. A foreign key would have cascaded them; without one they outlive the user.
const ACCOUNT_ONLY_TABLES: [&str; 6] = [
    "sessions",
    "login_keys",
    "oauth_access_tokens",
    "oauth_auth_codes",
    "oauth_device_codes",
    "user_badges",
];

/// spatie's `deleting` observers and the PHP app's own: a deleted user's blind indexes, roles,
/// permissions and sign-in credentials go with it, from every delete path (the settings form and the account merge). An
/// orphaned token no longer authenticates, but it is still data about a person who asked to be removed.
impl Hooks for User {
    /// spatie's CipherSweet observer, which runs on every save: `email` and `public_key` get fresh
    /// ciphertexts of the same plaintext, and both blind indexes are written again (`""`'s for a
    /// `NULL`), so a user missing them gets them back. Writes that run no hooks skip this too: bulk
    /// query updates and the session guard's remember token.
    async fn updating(&mut self, _changes: &Changes<Self>) -> laravel::Result<()> {
        let email = Self::decrypt("email", self.email.as_deref()).await?;
        let public_key = Self::decrypt("public_key", self.public_key.as_deref()).await?;
        self.email = Self::encrypt("email", email.as_deref()).await?;
        self.public_key = Self::encrypt("public_key", public_key.as_deref()).await?;

        self.save_blind_index("email", "email_index", email.as_deref()).await?;
        self.save_blind_index("public_key", "public_key_index", public_key.as_deref())
            .await
    }

    async fn deleting(&self) -> laravel::Result<()> {
        let id = self.id;
        db::query!("DELETE FROM blind_indexes WHERE indexable_type = {MORPH_TYPE} AND indexable_id = {id}")
            .delete()
            .await?;
        PersonalAccessToken::of(self).delete().await?;
        // Refresh tokens hang off the access token, not the user, so they go first.
        db::table("oauth_refresh_tokens")
            .filter(
                db::col("access_token_id").is_in(
                    db::table("oauth_access_tokens")
                        .select(["id"])
                        .filter(db::col("user_id").eq(id)),
                ),
            )
            .delete()
            .await?;
        for table in ACCOUNT_ONLY_TABLES {
            db::table(table).filter(db::col("user_id").eq(id)).delete().await?;
        }
        // spatie's HasRoles and HasPermissions detach both on `deleting`; syncing to nothing is that detach.
        self.roles().sync(Vec::<i64>::new()).await?;
        self.permissions().sync(Vec::<i64>::new()).await?;

        Ok(())
    }
}

impl User {
    /// The morph type of `model_has_roles`, `personal_access_tokens` and `blind_indexes`.
    pub const MORPH_TYPE: &str = MORPH_TYPE;

    /// The plaintext of the encrypted `email` column. The key is only needed for a user who has one.
    pub async fn email_address(&self) -> laravel::Result<Option<String>> {
        Self::decrypt("email", self.email.as_deref()).await
    }

    /// The plaintext of the encrypted `public_key` column, the LNURL login's linking key.
    pub async fn public_key_plaintext(&self) -> laravel::Result<Option<String>> {
        Self::decrypt("public_key", self.public_key.as_deref()).await
    }

    /// The npub the user signs in with, or `None` for a Lightning-only account. Shown in the user menu
    /// and on the profile so it can be handed to a meetup leader: accounts from Google sign-in have no
    /// nsec anywhere and no other place to look it up.
    pub fn npub(&self) -> Option<&str> {
        self.nostr.as_deref().filter(|nostr| nostr.starts_with("npub1"))
    }

    /// The npub shortened for tight spaces, such as `npub1abcd…wxyz`.
    pub fn short_npub(&self) -> Option<String> {
        self.npub().map(shorten)
    }

    /// The name other people see: [`display_name`] of the stored one, else the short npub.
    pub fn display_name(&self) -> Option<String> {
        display_name(&self.name).or_else(|| self.short_npub())
    }

    /// Spatie's `hasRole` for one role name, regardless of guard.
    pub async fn has_role(&self, role: &str) -> laravel::Result<bool> {
        self.has_any_role(&[role]).await
    }

    /// The names of the user's roles, read once per request.
    pub async fn role_names(&self) -> laravel::Result<Arc<Vec<String>>> {
        role_names(self.id).await
    }

    pub async fn has_any_role(&self, roles: &[&str]) -> laravel::Result<bool> {
        let held = self.role_names().await?;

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

    /// `whereBlind('public_key', 'public_key_index', $key)`: the user whose LNURL linking key it is.
    /// Unlike PHP's unordered `first()`, a key several users share picks the oldest of them, and
    /// a user without a key is never picked: `""` is the blind index of every `NULL` key.
    pub async fn find_by_public_key(key: &str) -> laravel::Result<Option<Self>> {
        if key.is_empty() {
            return Ok(None);
        }
        let ciphersweet = laravel::resolve::<CipherSweet>().await?;
        let value = ciphersweet
            .field("users", "public_key")
            .blind_index("public_key_index", key)?;

        let users = Self::query()
            .filter(
                Self::public_key.is_not_null()
                    & db::raw!(
                        "EXISTS (SELECT 1 FROM blind_indexes b WHERE b.indexable_type = {MORPH_TYPE}
                    AND b.indexable_id = users.id AND b.name = 'public_key_index' AND b.value = {value})"
                    ),
            )
            .order_by(Self::id)
            .get()
            .await?;
        if users.len() > 1 {
            let user_ids: Vec<i64> = users.iter().map(|user| user.id).collect();
            tracing::warn!(
                ?user_ids,
                "LNURL linking key shared by several users; the oldest logs in"
            );
        }

        Ok(users.into_iter().next())
    }

    /// `User::create` of a first login, a lecturer with a random name. spatie's `UsesCipherSweet`
    /// encrypts `email` and `public_key` and saves a blind index for each, `""`'s for a `NULL`.
    pub async fn create_for_login(email: &str, public_key: Option<&str>, nostr: Option<&str>) -> laravel::Result<Self> {
        let user = create!(User {
            name: laravel::str::random(10),
            email: Self::encrypt("email", Some(email)).await?,
            public_key: Self::encrypt("public_key", public_key).await?,
            nostr: nostr.map(str::to_owned),
            is_lecturer: true,
        })
        .await?;

        user.save_blind_index("email", "email_index", Some(email)).await?;
        user.save_blind_index("public_key", "public_key_index", public_key)
            .await?;

        Ok(user)
    }

    /// The LNURL `change` flow: the user's linking key replaced, the pending change cleared. The
    /// `updating` hook writes its blind index.
    pub async fn link_public_key(&mut self, key: &str) -> laravel::Result<()> {
        update!(self {
            public_key: Self::encrypt("public_key", Some(key)).await?,
            change: None::<String>,
            change_time: None::<Timestamp>,
        })
        .await
    }

    /// A merge's `$survivor->public_key = $key; $survivor->save()`. The `updating` hook writes its
    /// blind index.
    pub async fn assign_public_key(&mut self, key: &str) -> laravel::Result<()> {
        update!(self {
            public_key: Self::encrypt("public_key", Some(key)).await?
        })
        .await
    }

    /// `UserController::update`'s `$user->update(['name' => …])`. CipherSweet's fresh ciphertexts
    /// make every Eloquent save dirty, so the PHP app writes even an unchanged name: `updated_at`
    /// is set here so the update, and with it the `updating` hook, always runs.
    pub async fn rename(&mut self, name: &str) -> laravel::Result<()> {
        update!(self {
            name: name.to_owned(),
            updated_at: laravel::now(),
        })
        .await
    }

    /// `$user->lang_country = …; $user->save()` of the language switch and the login listener. As in
    /// `rename`, the save is written even when the language is unchanged.
    pub async fn save_lang_country(&mut self, lang_country: &str) -> laravel::Result<()> {
        update!(self {
            lang_country: Some(lang_country.to_owned()),
            updated_at: laravel::now(),
        })
        .await
    }

    async fn encrypt(field: &str, plaintext: Option<&str>) -> laravel::Result<Option<String>> {
        let Some(plaintext) = plaintext else {
            return Ok(None);
        };

        let ciphersweet = laravel::resolve::<CipherSweet>().await?;
        Ok(Some(ciphersweet.field("users", field).encrypt(plaintext)?))
    }

    pub(crate) async fn save_blind_index(
        &self,
        field: &str,
        index: &str,
        plaintext: Option<&str>,
    ) -> laravel::Result<()> {
        let ciphersweet = laravel::resolve::<CipherSweet>().await?;
        let value = ciphersweet
            .field("users", field)
            .blind_index(index, plaintext.unwrap_or_default())?;
        let id = self.id;

        db::query!(
            "INSERT INTO blind_indexes (indexable_type, indexable_id, name, value)
            VALUES ({MORPH_TYPE}, {id}, {index}, {value})
            ON CONFLICT (indexable_type, indexable_id, name) DO UPDATE SET value = EXCLUDED.value"
        )
        .insert()
        .await?;

        Ok(())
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

#[cfg(test)]
mod tests {
    use super::display_name;

    const NPUB: &str = "npub1sg6plzptd64u62a878hep2kev88swjh3tw00gjsfl8f237lmu63q0uf63m";
    const HEX: &str = "82341f882b6eabcd2ba7f1ef90aad961cf074af15b9ef44a09f9d2a8fbfbe6a2";

    #[test]
    fn a_plain_name_is_shown_as_it_is() {
        assert_eq!(display_name("  Satoshi Nakamoto ").as_deref(), Some("Satoshi Nakamoto"));
        assert_eq!(display_name("@satoshi").as_deref(), Some("@satoshi"));
        assert_eq!(display_name("foo@localhost").as_deref(), Some("foo@localhost"));
    }

    #[test]
    fn a_name_holding_an_email_address_is_never_shown() {
        for name in ["max@example.com", "Max (max.mustermann@mail.example.de)", "<a@b.io>"] {
            assert_eq!(display_name(name), None, "{name}");
        }
    }

    #[test]
    fn a_public_key_is_shortened() {
        assert_eq!(display_name(NPUB).as_deref(), Some("npub1sg6p…f63m"));
        assert_eq!(display_name(HEX).as_deref(), Some("82341f882…e6a2"));
        assert_eq!(
            display_name(&format!("Bob {NPUB}")).as_deref(),
            Some("Bob npub1sg6p…f63m")
        );
    }

    #[test]
    fn a_blank_name_leaves_nothing_to_show() {
        assert_eq!(display_name(""), None);
        assert_eq!(display_name(" \t "), None);
    }
}
