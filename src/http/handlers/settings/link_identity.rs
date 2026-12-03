//! `settings.link-identity`: a Lightning account proves a Nostr key and takes it over. If another
//! account already signs in with that key, it is merged into this one (`MergeUserAccounts`) and
//! deleted. The proof is a sub-resource, [`super::identity_proof`].

use laravel::db::{self, col};
use laravel::inertia::{self, Page};
use laravel::model::update;
use laravel::prelude::*;
use laravel::session::Session;
use laravel::validation::{ValidRequest, invalid};
use serde::Serialize;

use super::{SettingsNav, settings_url};
use crate::http::pages::{LocalMoment, Seo, Visit, seo};
use crate::localization;
use crate::login::nostr_profile::{self, NostrProfile};
use crate::login::{self, CHALLENGE_TTL_SECONDS, merge};
use crate::models::{Meetup, User};

pub const CHALLENGE: &str = "merge_nostr_challenge";
pub const CHALLENGE_EXPIRES_AT: &str = "merge_nostr_challenge_expires_at";
/// The npub a signature proved, kept server-side so the confirmation can't name another account.
pub const VERIFIED_NPUB: &str = "merge_verified_npub";
/// The Nostr profile the picker offered, from which the confirmation re-derives a Nostr pick.
pub const NOSTR_PROFILE: &str = "merge_nostr_profile";

/// The content the signed event must carry, so the signer shows what is being signed and a relayed
/// bare challenge from a phishing page is refused. Untranslated: the check is locale-independent.
pub const MERGE_INTENT: &str = "einundzwanzig.space: Nostr-Konto mit Portal-Konto verbinden";

#[derive(Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Mode {
    /// Both identities are on the account.
    Linked,
    /// Signed in with Nostr only: an old Lightning account is claimed by signing in with it.
    LightningHint,
    ProveNostr,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LinkIdentity {
    seo: Seo,
    nav: SettingsNav,
    mode: Mode,
    challenge: Option<String>,
    intent: &'static str,
    proof: Option<Proof>,
    /// `POST { event }`; `DELETE` forgets the proof (`Abbrechen`).
    proof_url: String,
    /// `POST { photo, name, acknowledgedBackup }`.
    confirm_url: String,
    dashboard_url: String,
}

/// The confirm step: the proven npub, both accounts, and the profile picker.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Proof {
    npub: String,
    will_merge: bool,
    survivor: AccountInfo,
    loser: Option<AccountInfo>,
    /// `None` until track D fetches profiles from relays.
    nostr_profile: Option<NostrProfile>,
    photo_options: Vec<ProfileOption>,
    name_options: Vec<ProfileOption>,
    /// `applyDefaultChoices`.
    choices: Choices,
}

/// `accountInfo()`: what an account brings into the merge, read from the database.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AccountInfo {
    id: i64,
    name: String,
    photo: String,
    has_photo: bool,
    created_at: Option<LocalMoment>,
    reputation: i32,
    has_lightning: bool,
    has_nostr: bool,
    roles: Vec<String>,
    leader_meetups: Vec<String>,
    member_meetups: Vec<String>,
    /// Created records per category, only those with any.
    counts: Vec<CreatedCount>,
}

#[derive(Serialize)]
struct CreatedCount {
    label: String,
    count: u64,
}

#[derive(Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Source {
    Survivor,
    Loser,
    Nostr,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProfileOption {
    source: Source,
    preview: String,
    /// The current account has no photo, so this one would be its first.
    is_new: bool,
}

#[derive(Serialize)]
struct Choices {
    photo: Source,
    name: Source,
}

/// The `created_by` tables `accountInfo()` counts, with their labels.
const CREATED_CATEGORIES: [(&str, &str); 11] = [
    ("meetups", "Meetups erstellt"),
    ("cities", "Städte"),
    ("lecturers", "Referenten"),
    ("courses", "Kurse"),
    ("course_events", "Kurs-Termine"),
    ("meetup_events", "Meetup-Termine"),
    ("podcasts", "Podcasts"),
    ("episodes", "Episoden"),
    ("libraries", "Bibliotheken"),
    ("library_items", "Bibliotheks-Einträge"),
    ("self_hosted_services", "Services"),
];

/// `mount()`: the mode, a fresh challenge while a proof is possible, and the confirm step once a
/// signature proved an npub.
pub async fn show(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Page> {
    let visit = Visit::of(&request).await?;
    let session = request.session()?;

    let mode = match (&user.nostr, &user.public_key) {
        (Some(_), Some(_)) => Mode::Linked,
        (Some(_), None) => Mode::LightningHint,
        (None, _) => Mode::ProveNostr,
    };
    let (challenge, proof) = if mode == Mode::ProveNostr {
        let npub = verified_npub(session);
        let proof = match npub {
            Some(npub) => Some(Proof::of(&user, npub, session).await?),
            None => None,
        };
        (Some(issue_challenge(session)), proof)
    } else {
        (None, None)
    };

    Ok(inertia::render(
        "Settings/LinkIdentity",
        LinkIdentity {
            seo: Seo::new(&visit, seo::SETTINGS_LINK_IDENTITY).await?,
            nav: SettingsNav::of(&visit),
            mode,
            challenge,
            intent: MERGE_INTENT,
            proof,
            proof_url: settings_url(&visit, "link-identity/proof"),
            confirm_url: settings_url(&visit, "link-identity"),
            dashboard_url: dashboard_url(&request)?,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Confirm {
    photo: Option<String>,
    name: Option<String>,
    #[serde(rename = "acknowledgedBackup")]
    acknowledged_backup: Option<bool>,
}

/// `confirmMerge`: the npub comes from the session and the other account is looked up again, so
/// the client can't choose which account is absorbed. Only the picked sources come from the
/// client; their values are read here.
pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    input: ValidRequest<Confirm>,
) -> laravel::Result<Redirect> {
    let (form, request) = input.into_parts();
    let session = request.session()?;

    let Some(npub) = verified_npub(session).filter(|_| user.nostr.is_none()) else {
        session.forget(VERIFIED_NPUB);
        invalid!(nostr => localization::trans("Bitte signiere zuerst erneut.").await?);
    };
    if form.acknowledged_backup != Some(true) {
        invalid!("acknowledgedBackup" => localization::trans("Bitte bestätige, dass du deinen Nostr-Schlüssel gesichert hast.").await?);
    }

    let loser = other_account(&user, &npub).await?;
    let nostr_profile = session.get::<Option<NostrProfile>>(NOSTR_PROFILE).flatten();
    let name = match form.name.as_deref() {
        Some("loser") => loser.as_ref().map(|loser| loser.name.clone()),
        Some("nostr") => nostr_profile.as_ref().and_then(|profile| profile.name.clone()),
        _ => Some(user.name.clone()),
    }
    .filter(|name| !name.is_empty());
    let photo_path = match form.photo.as_deref() {
        Some("loser") => loser.as_ref().and_then(|loser| loser.profile_photo_path.clone()),
        Some("nostr") => match nostr_profile
            .and_then(|profile| profile.picture)
            .filter(|url| !url.is_empty())
        {
            Some(url) => nostr_profile::store_photo(&url).await?,
            None => None,
        },
        _ => None,
    }
    .filter(|path| !path.is_empty());

    let merged = loser.is_some();
    match loser {
        Some(loser) => {
            let actor = user.id;
            merge::merge(&mut user, loser, &npub, "nostr_into_lightning", Some(actor)).await?;
        }
        None => update!(user { nostr: Some(npub) }).await?,
    }

    // Lightning sign-in is refused from now on. The key stays, so a Lightning login still finds
    // this account and its retirement notice instead of creating an orphan.
    let lightning_retired_at = user
        .public_key
        .is_some()
        .then(|| laravel::now().timestamp())
        .or(user.lightning_retired_at);
    let name = name.unwrap_or_else(|| user.name.clone());
    let profile_photo_path = photo_path.or_else(|| user.profile_photo_path.clone());
    update!(user {
        lightning_retired_at: lightning_retired_at,
        name: name,
        profile_photo_path: profile_photo_path,
    })
    .await?;

    session.forget(VERIFIED_NPUB);
    session.forget(NOSTR_PROFILE);
    let status = if merged {
        "Dein Nostr-Konto wurde erfolgreich verbunden. Lightning ist für dieses Konto jetzt deaktiviert — melde dich künftig mit Nostr an. Die Companion-App wurde dabei abgemeldet: melde dich dort einmalig neu mit deinem Nostr-Schlüssel an."
    } else {
        "Dein Nostr-Konto wurde erfolgreich verbunden. Lightning ist für dieses Konto jetzt deaktiviert — melde dich künftig mit Nostr an."
    };
    inertia::flash("status", localization::trans(status).await?)?;

    Ok(Redirect::to(dashboard_url(&request)?))
}

impl Proof {
    async fn of(user: &User, npub: String, session: &Session) -> laravel::Result<Self> {
        let loser = other_account(user, &npub).await?;
        let survivor = AccountInfo::of(user).await?;
        let loser = match &loser {
            Some(loser) => Some(AccountInfo::of(loser).await?),
            None => None,
        };
        let nostr_profile = nostr_profile::fetch(&npub).await?;
        session.put(NOSTR_PROFILE, &nostr_profile);

        // `profileFields()`: the sources that carry a value.
        let mut photo_options = vec![ProfileOption {
            source: Source::Survivor,
            preview: survivor.photo.clone(),
            is_new: false,
        }];
        if let Some(loser) = loser.as_ref().filter(|loser| loser.has_photo) {
            photo_options.push(ProfileOption {
                source: Source::Loser,
                preview: loser.photo.clone(),
                is_new: !survivor.has_photo,
            });
        }
        let profile = nostr_profile.as_ref();
        if let Some(picture) = profile
            .and_then(|profile| profile.picture.clone())
            .filter(|url| !url.is_empty())
        {
            photo_options.push(ProfileOption {
                source: Source::Nostr,
                preview: picture,
                is_new: !survivor.has_photo,
            });
        }
        let name_options: Vec<ProfileOption> = [
            (Source::Survivor, Some(survivor.name.clone())),
            (Source::Loser, loser.as_ref().map(|loser| loser.name.clone())),
            (Source::Nostr, profile.and_then(|profile| profile.name.clone())),
        ]
        .into_iter()
        .filter_map(|(source, name)| {
            name.filter(|name| not_empty(name)).map(|preview| ProfileOption {
                source,
                preview,
                is_new: false,
            })
        })
        .collect();

        let choices = Choices {
            photo: default_choice(survivor.has_photo, &photo_options),
            name: default_choice(not_empty(&survivor.name), &name_options),
        };

        Ok(Self {
            will_merge: loser.is_some(),
            npub,
            survivor,
            loser,
            nostr_profile,
            photo_options,
            name_options,
            choices,
        })
    }
}

/// `! empty($name)` as `profileFields()` checks it: PHP's `empty` also treats `"0"` as blank.
fn not_empty(name: &str) -> bool {
    !name.is_empty() && name != "0"
}

/// `applyDefaultChoices`: the current account where it has a value, else Nostr, else the other
/// account.
fn default_choice(survivor_has: bool, options: &[ProfileOption]) -> Source {
    let available = |source| options.iter().any(|option| option.source == source);
    if survivor_has && available(Source::Survivor) {
        return Source::Survivor;
    }

    [Source::Nostr, Source::Loser, Source::Survivor]
        .into_iter()
        .find(|source| available(*source))
        .or_else(|| options.first().map(|option| option.source))
        .unwrap_or(Source::Survivor)
}

impl AccountInfo {
    async fn of(user: &User) -> laravel::Result<Self> {
        let led_ids = Meetup::query()
            .has_where(Meetup::leaders, User::id.eq(user.id))
            .pluck(Meetup::id)
            .await?;
        let leader_meetups = Meetup::query()
            .filter(Meetup::id.is_in(&led_ids))
            .order_by(Meetup::id.asc())
            .pluck(Meetup::name)
            .await?;
        let member_meetups = Meetup::query()
            .filter(
                (Meetup::created_by.eq(user.id) | Meetup::users.exists_where(User::id.eq(user.id)))
                    & Meetup::id.is_not_in(&led_ids),
            )
            .order_by(Meetup::id.asc())
            .pluck(Meetup::name)
            .await?;

        let mut counts = Vec::new();
        for (table, label) in CREATED_CATEGORIES {
            let count = db::table(table).filter(col("created_by").eq(user.id)).count().await?;
            if count > 0 {
                counts.push(CreatedCount {
                    label: localization::trans(label).await?,
                    count,
                });
            }
        }
        let votes = db::table("votes").filter(col("user_id").eq(user.id)).count().await?;
        if votes > 0 {
            counts.push(CreatedCount {
                label: localization::trans("Votes").await?,
                count: votes,
            });
        }

        let roles = user.role_names().await?.to_vec();

        Ok(Self {
            id: user.id,
            name: user.name.clone(),
            photo: user.profile_photo_url().await?,
            has_photo: user.profile_photo_path.is_some(),
            created_at: user.created_at.map(LocalMoment::of),
            reputation: user.reputation,
            has_lightning: user.public_key.as_deref().is_some_and(|key| !key.is_empty()),
            has_nostr: user.nostr.as_deref().is_some_and(|npub| !npub.is_empty()),
            roles,
            leader_meetups,
            member_meetups,
            counts,
        })
    }
}

/// `issueChallenge()`: a fresh challenge for the next signature, valid for five minutes.
fn issue_challenge(session: &Session) -> String {
    let challenge = login::challenge();
    session.put(CHALLENGE, &challenge);
    session.put(
        CHALLENGE_EXPIRES_AT,
        laravel::now().timestamp().as_second() + CHALLENGE_TTL_SECONDS,
    );

    challenge
}

fn verified_npub(session: &Session) -> Option<String> {
    session.get::<String>(VERIFIED_NPUB).filter(|npub| !npub.is_empty())
}

/// The other account that signs in with `npub`, the one a merge absorbs.
async fn other_account(user: &User, npub: &str) -> laravel::Result<Option<User>> {
    User::query()
        .filter(User::nostr.eq(npub) & User::id.ne(user.id))
        .first()
        .await
}

/// `dashboardUrl()`, under the chosen language's country.
fn dashboard_url(request: &Request) -> laravel::Result<String> {
    Ok(crate::http::url::to(&format!(
        "{}/dashboard",
        crate::php::route_parameter(&crate::http::handlers::auth::session_country(request)?)
    )))
}
