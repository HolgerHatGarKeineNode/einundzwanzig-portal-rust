use std::sync::LazyLock;

use laravel::auth::policy;
use laravel::model::{
    BelongsTo, BelongsToMany, Changes, Draft, Faker, HasMany, HasOne, Hooks, IntoCreate, MorphOne, create, factory,
    join_row, joined, model, update,
};
use laravel::time::Timestamp;
use laravel::time::tz::TimeZone;
use regex::Regex;

use crate::models::{City, Media, MeetupEvent, User};

#[model(morph = "App\\Models\\Meetup", hooks)]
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
    /// The first slug the meetup ever had, if it has changed since.
    #[has_one(oldest_of_many)]
    pub original_slug_redirect: HasOne<Option<MeetupSlugRedirect>>,
}

/// A slug a meetup gave up, still answered with a redirect to it (issue #167).
#[model]
pub struct MeetupSlugRedirect {
    pub id: i64,
    pub meetup_id: i64,
    pub slug: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

/// The PHP app's saving listeners: `NormalizesText` (`name` a label, `intro` prose) and, on create,
/// `HasSlug`, which never regenerates the slug afterwards.
impl Hooks for Meetup {
    async fn creating(meetup: &mut Draft<Self>) -> laravel::Result<()> {
        if let Some(name) = meetup.get(Meetup::name) {
            let name = crate::php::label(name);
            meetup.set(Meetup::name, name);
        }
        if let Some(Some(intro)) = meetup.get(Meetup::intro) {
            let intro = crate::php::trim(intro).to_owned();
            meetup.set(Meetup::intro, (!intro.is_empty()).then_some(intro));
        }
        if meetup.get(Meetup::slug).is_none() {
            let name = meetup.get(Meetup::name).cloned().unwrap_or_default();
            let slug = crate::php::slug::unique(&name, |slug| async move {
                Meetup::query().filter(Meetup::slug.eq(slug)).exists().await
            })
            .await?;
            meetup.set(Meetup::slug, slug);
        }

        Ok(())
    }

    /// Issue #167: a changed slug leaves a redirect behind, however the slug was changed.
    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        self.name = crate::php::label(&self.name);
        self.intro = self
            .intro
            .take()
            .map(|intro| crate::php::trim(&intro).to_owned())
            .filter(|intro| !intro.is_empty());
        if changes.has(Meetup::slug) {
            let retired: &str = changes.old(Meetup::slug);
            retire_slug(self.id, retired, &self.slug).await?;
        }

        Ok(())
    }
}

/// Taking back a slug it gave up makes that slug live again; the slug it leaves keeps redirecting
/// here, even if another meetup held it before (`updateOrCreate` by slug).
async fn retire_slug(meetup_id: i64, retired: &str, current: &str) -> laravel::Result<()> {
    MeetupSlugRedirect::query()
        .filter(MeetupSlugRedirect::meetup_id.eq(meetup_id) & MeetupSlugRedirect::slug.eq(current))
        .delete()
        .await?;
    if crate::php::trim(retired).is_empty() || retired == current {
        return Ok(());
    }
    match MeetupSlugRedirect::query()
        .filter(MeetupSlugRedirect::slug.eq(retired))
        .first()
        .await?
    {
        Some(mut redirect) if redirect.meetup_id != meetup_id => {
            update!(redirect { meetup_id: meetup_id }).await?;
        }
        Some(_) => {}
        None => {
            create!(MeetupSlugRedirect {
                meetup_id: meetup_id,
                slug: retired
            })
            .await?;
        }
    }

    Ok(())
}

impl Meetup {
    /// `stableSlug()`: the slug the meetup was created with, for consumers that key records by it.
    /// Reads the loaded `original_slug_redirect`.
    pub fn stable_slug(&self) -> &str {
        match &*self.original_slug_redirect {
            Some(redirect) => &redirect.slug,
            None => &self.slug,
        }
    }

    /// `resolveRouteBinding` for `{meetup:slug}`: the meetup carrying the slug, else the one that
    /// gave it up, with whether the slug is retired.
    pub async fn find_by_slug(slug: &str) -> laravel::Result<Option<(Self, bool)>> {
        if let Some(meetup) = Meetup::query().filter(Meetup::slug.eq(slug)).first().await? {
            return Ok(Some((meetup, false)));
        }
        let Some(redirect) = MeetupSlugRedirect::query()
            .filter(MeetupSlugRedirect::slug.eq(slug))
            .first()
            .await?
        else {
            return Ok(None);
        };

        Ok(Meetup::find(redirect.meetup_id).await?.map(|meetup| (meetup, true)))
    }

    /// `short_name`: the name without a leading "Einundzwanzig" for lists where every entry would
    /// repeat the brand. A name that is nothing but the prefix, or has it inside a word, stays.
    pub fn short_name(&self) -> &str {
        static PREFIX: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)^einundzwanzig(?:[\s\-–:|·]+)").expect("valid pattern"));
        match PREFIX.find(&self.name) {
            Some(prefix) if !crate::php::trim(&self.name[prefix.end()..]).is_empty() => &self.name[prefix.end()..],
            _ => &self.name,
        }
    }

    /// The PHP app's `logoSquare`: the logo cropped to 900 px WebP through the `/img` route, or
    /// the EINUNDZWANZIG logo, whose path doubles the `img/` segment there.
    pub fn logo_square_url(&self) -> String {
        let path = match &*self.logo {
            // `getPath()` after `storage/app/`: the disk's root folder, then `<id>/<file>`.
            Some(logo) => format!("{}/{}/{}", logo.disk_folder(), logo.id, logo.file_name),
            None => "img/einundzwanzig.png".to_owned(),
        };

        crate::http::url::to(&format!(
            "img/{}?w=900&h=900&fit=crop&fm=webp",
            crate::php::route_parameter(&path)
        ))
    }

    /// Spatie's `getFirstMediaUrl('logo')` over the loaded logo, with the collection's fallback.
    pub async fn logo_url(&self) -> laravel::Result<String> {
        match &*self.logo {
            Some(logo) => logo.url().await,
            None => Ok(crate::http::url::to("img/domains/de-DE.jpg")),
        }
    }

    /// Whether the user has the meetup in "Meine Meetups", as leader or member.
    pub async fn has_member(&self, user: &User) -> laravel::Result<bool> {
        self.users().query().filter(User::id.eq(user.id)).exists().await
    }

    /// Reads the loaded `leaders` when a list loaded them for all its rows, else asks the database.
    pub async fn is_leader(&self, user: &User) -> laravel::Result<bool> {
        match self.leaders.try_loaded() {
            Some(leaders) => Ok(leaders.iter().any(|leader| leader.id == user.id)),
            None => self.leaders().query().filter(User::id.eq(user.id)).exists().await,
        }
    }

    /// `Meetup::recalculateActivity`: the start of the latest event that has begun, and whether the
    /// meetup counts as active (an event within the last year, one ahead, or a series still
    /// running). Written without touching the model events, then recorded as a change by hand when
    /// either value moved.
    pub async fn recalculate_activity(&mut self, actor: Option<i64>) -> laravel::Result<()> {
        let now = laravel::now().timestamp();
        let events = || MeetupEvent::query().filter(MeetupEvent::meetup_id.eq(self.id));

        let last_event_at = events()
            .filter(MeetupEvent::start.le(now))
            .max(MeetupEvent::start)
            .await?;
        let has_future_event = events().filter(MeetupEvent::start.gt(now)).exists().await?;
        let has_active_recurrence = events()
            .filter(
                MeetupEvent::recurrence_type.is_not_null()
                    & MeetupEvent::recurrence_end_date.is_not_null()
                    & MeetupEvent::recurrence_end_date.ge(now),
            )
            .exists()
            .await?;

        // Carbon's `subYear()`, which overflows February 29th into March 1st.
        let threshold = crate::models::recurrence::add_months(now.to_zoned_datetime(TimeZone::UTC).datetime(), -12)
            .to_zoned_datetime(TimeZone::UTC)?
            .timestamp();
        let is_active =
            last_event_at.is_some_and(|last| last >= threshold) || has_future_event || has_active_recurrence;

        if is_active == self.is_active && last_event_at == self.last_event_at {
            return Ok(());
        }
        self.update()
            .is_active(is_active)
            .last_event_at(last_event_at)
            .quietly()
            .await?;

        crate::changes::meetup(self, crate::changes::Action::Updated, actor).await
    }

    /// `Meetup::created`: the creator joins as a leader, so the meetup shows in their meetups.
    pub async fn add_creator_as_leader(&self) -> laravel::Result<()> {
        match self.created_by {
            Some(creator) => self.promote_leader(creator).await,
            None => Ok(()),
        }
    }

    /// `promoteLeader`: `syncWithoutDetaching` with `is_leader = true`.
    pub async fn promote_leader(&self, user_id: i64) -> laravel::Result<()> {
        let joined = self.users().query().filter(User::id.eq(user_id)).exists().await?;
        if joined {
            self.users()
                .update_join_row(user_id, joined!(MeetupUser { is_leader: true }))
                .await?;
        } else {
            self.users()
                .attach((user_id, joined!(MeetupUser { is_leader: true })))
                .await?;
        }

        Ok(())
    }

    /// `demoteLeader`: the creator stays a leader; anyone else keeps the membership.
    pub async fn demote_leader(&self, user_id: i64) -> laravel::Result<()> {
        if self.created_by == Some(user_id) {
            return Ok(());
        }
        self.users()
            .update_join_row(user_id, joined!(MeetupUser { is_leader: false }))
            .await?;

        Ok(())
    }

    /// `addMember`: joins the user as a plain member; `false` when they already belong.
    pub async fn add_member(&self, user: &User) -> laravel::Result<bool> {
        if self.has_member(user).await? {
            return Ok(false);
        }
        self.users()
            .attach((user.id, joined!(MeetupUser { is_leader: false })))
            .await?;

        Ok(true)
    }

    /// `removeMember`.
    pub async fn remove_member(&self, user_id: i64) -> laravel::Result<bool> {
        Ok(self.users().detach(user_id).await? > 0)
    }

    /// `leaders()`: the leaders in the database's order, the creator first.
    pub async fn leader_list(&self) -> laravel::Result<Vec<User>> {
        let mut leaders = self.leaders().get().await?;
        leaders.sort_by_key(|leader| Some(leader.id) != self.created_by);

        Ok(leaders)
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
