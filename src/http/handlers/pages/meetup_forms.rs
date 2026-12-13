//! `meetups.create` and `meetups.edit`: the organiser's form for a meetup, with its logo, the
//! inline "Stadt hinzufügen" dialog (`meetup_form_cities`) and, on the edit page, the leaders.

use laravel::config::Section;
use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::MorphType;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use serde::Serialize;
use serde_json::{Map, Value};

use super::meetup_event_forms::authorize;
use crate::config::services::NostrConfig;
use crate::http::handlers::meetups;
use crate::http::pages::seo::{self, SeoPage};
use crate::http::pages::{LocalMoment, Seo, Visit, existing_country};
use crate::http::requests::input;
use crate::http::requests::meetup::{self as requests, Rules};
use crate::http::url;
use crate::localization::{trans, trans_with};
use crate::models::{City, Country, Meetup, MeetupPolicy, MeetupSlugRedirect, User};
use crate::nostr::address::{self, AddressState};
use crate::nostr::outbox;
use crate::php::validate::Validator;

/// `RateLimiter::tooManyAttempts(Meetup::updateRateLimitKey($id), 10)`, hit for an hour.
const UPDATES_PER_HOUR: u32 = 10;

/// The optional logo of a form save; the other fields are read as the request's input.
#[laravel::input]
#[validate(authenticated)]
pub struct LogoUpload {
    pub logo: Option<UploadedFile>,
}

/// The form's fields, named as the PHP component's public properties.
#[derive(Serialize)]
struct FormValues {
    name: String,
    /// Edit page only (issue #167).
    #[serde(skip_serializing_if = "Option::is_none")]
    slug: Option<String>,
    city_id: Option<String>,
    intro: Option<String>,
    telegram_link: Option<String>,
    webpage: Option<String>,
    twitter_username: Option<String>,
    matrix_group: Option<String>,
    nostr: Option<String>,
    simplex: Option<String>,
    signal: Option<String>,
    community: Option<String>,
    github_data: Option<String>,
    visible_on_map: bool,
    rsvp_enabled: bool,
    attendees_public: bool,
    nostr_publishing_enabled: bool,
}

/// What the edit page shows of the meetup besides its fields.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FormMeetup {
    id: i64,
    name: String,
    logo: Option<String>,
    creator_name: Option<String>,
    created_at: Option<LocalMoment>,
    updated_at: Option<LocalMoment>,
    nostr_address: Option<AddressState>,
}

/// The edit page's address field (issue #167).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SlugField {
    /// The saved slug, which "Zurücksetzen" brings back.
    current: String,
    /// `Str::slug($name)`: "Aus dem Namen erzeugen" hides while the slug is this.
    name_slug: String,
    /// `url($country.'/meetup').'/'`, the country of the meetup's city.
    base: String,
    /// `slugRedirects()->latest('id')`: every address that still redirects here.
    retired: Vec<String>,
    /// The flash of a save that changed the slug.
    status: Option<String>,
    /// `updatedSlug()`'s live check (`meetup_form_slugs::show`).
    check: String,
}

#[derive(Serialize)]
struct CityOption {
    id: i64,
    label: String,
}

#[derive(Serialize)]
struct CountryOption {
    id: i64,
    name: String,
    flag: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LeaderRow {
    id: i64,
    name: String,
    nostr: Option<String>,
    avatar: String,
    is_creator: bool,
}

#[derive(Serialize)]
struct FormUrls {
    submit: String,
    cities: String,
    leaders: Option<String>,
}

/// `meetups.create`: an empty form, shown on the map unless the organiser says otherwise.
pub async fn create(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Page> {
    let country = existing_country(&request).await?;
    if !MeetupPolicy::create(&user) {
        return Err(laravel::abort(403));
    }
    let form = FormValues {
        name: String::new(),
        slug: None,
        city_id: None,
        intro: None,
        telegram_link: None,
        webpage: None,
        twitter_username: None,
        matrix_group: None,
        nostr: None,
        simplex: None,
        signal: None,
        community: None,
        github_data: None,
        visible_on_map: true,
        rsvp_enabled: true,
        attendees_public: true,
        nostr_publishing_enabled: false,
    };
    let urls = FormUrls {
        submit: url::to(&format!("{country}/meetups")),
        cities: url::to(&format!("{country}/meetup-cities")),
        leaders: None,
    };

    render(&request, seo::MEETUPS_CREATE, None, form, urls, None, None).await
}

/// `createMeetup`: the meetup, its creator as leader, the change recorded, then the logo.
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let country = existing_country(&request).await?;
    let upload: LogoUpload = request.validate().await?;
    let input = input(&request);
    let fields = requests::validate(&input, Rules::FormCreate, upload.logo.as_ref()).await?;

    let meetup = meetups::create(&fields, &user).await?;
    if let Some(logo) = &upload.logo {
        crate::media::add(MorphType::of::<Meetup>(), meetup.id, "logo", &meetup.name, logo).await?;
    }

    Ok(Redirect::to(edit_url(&country, &meetup)).with("status", trans("Meetup erfolgreich erstellt!").await?))
}

/// `meetups.edit`: only who may update the meetup reaches it.
pub async fn edit(
    Authenticated(user): Authenticated<User>,
    mut meetup: Meetup,
    nostr: Section<NostrConfig>,
    request: Request,
) -> laravel::Result<Page> {
    let country = authorize(&request, &user, &meetup).await?;
    meetup
        .load((Meetup::logo, Meetup::creator, Meetup::city.with(City::country)))
        .await?;

    let form = FormValues {
        name: meetup.name.clone(),
        slug: Some(meetup.slug.clone()),
        city_id: Some(meetup.city_id.to_string()),
        intro: meetup.intro.clone(),
        telegram_link: meetup.telegram_link.clone(),
        webpage: meetup.webpage.clone(),
        twitter_username: meetup.twitter_username.clone(),
        matrix_group: meetup.matrix_group.clone(),
        nostr: meetup.nostr.clone(),
        simplex: meetup.simplex.clone(),
        signal: meetup.signal.clone(),
        community: meetup.community.clone(),
        github_data: meetup.github_data.as_ref().map(Value::to_string),
        visible_on_map: meetup.visible_on_map,
        rsvp_enabled: meetup.rsvp_enabled,
        attendees_public: meetup.attendees_public,
        nostr_publishing_enabled: meetup.nostr_publishing_enabled,
    };
    let shown = FormMeetup {
        id: meetup.id,
        name: meetup.name.clone(),
        // The edit page showed the original, not a conversion.
        logo: match meetup.logo.as_ref() {
            Some(logo) => Some(logo.url().await?),
            None => None,
        },
        creator_name: meetup.creator.as_ref().and_then(User::display_name),
        created_at: meetup.created_at.map(LocalMoment::of),
        updated_at: meetup.updated_at.map(LocalMoment::of),
        // As if publishing were on: the page follows the switch before it is saved.
        nostr_address: address::state(
            meetup.nostr_coordinate.as_deref(),
            true,
            outbox::cached_write_relays(nostr.publisher(), nostr.relays()).await,
        ),
    };
    let leaders = leader_rows(&meetup).await?;
    let slug = SlugField {
        current: meetup.slug.clone(),
        name_slug: crate::php::slug::slug(&meetup.name),
        // url() drops a trailing slash; OLD appends it after: url($country.'/meetup').'/'.
        base: format!(
            "{}/",
            url::to(&format!("{}/meetup", meetup.city.country.code.to_lowercase()))
        ),
        retired: MeetupSlugRedirect::query()
            .filter(MeetupSlugRedirect::meetup_id.eq(meetup.id))
            .order_by(MeetupSlugRedirect::id.desc())
            .get()
            .await?
            .into_iter()
            .map(|redirect| redirect.slug)
            .collect(),
        status: request
            .session()
            .ok()
            .and_then(|session| session.get::<String>("slug_status")),
        check: url::to(&format!("{country}/meetups/{}/slug", meetup.id)),
    };
    let urls = FormUrls {
        submit: url::to(&format!("{country}/meetups/{}", meetup.id)),
        cities: url::to(&format!("{country}/meetup-cities")),
        leaders: Some(url::to(&format!("{country}/meetups/{}/leaders", meetup.id))),
    };

    render(
        &request,
        seo::MEETUPS_EDIT,
        Some(shown),
        form,
        urls,
        Some(leaders),
        Some(slug),
    )
    .await
}

/// `updateMeetup`: at most ten saves an hour per user; a new logo replaces the old one.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut meetup: Meetup,
    request: Request,
) -> laravel::Result<Redirect> {
    let country = authorize(&request, &user, &meetup).await?;
    let key = format!("meetup-update:{}", user.id);
    let limit = Limit::per_hour(UPDATES_PER_HOUR);
    if rate_limit::check(&key, limit).await?.is_err() {
        let empty = Map::new();
        let mut validator = Validator::new(&empty);
        validator.add(
            "rateLimit",
            trans("Zu viele Änderungen in kurzer Zeit. Bitte versuche es in einer Stunde erneut.").await?,
        );
        validator.finish()?;
    }
    let upload: LogoUpload = request.validate().await?;
    let mut input = input(&request);
    match requests::changed_slug(&input, &meetup.slug) {
        Some(slug) => input.insert("slug".into(), slug.into()),
        None => input.remove("slug"),
    };
    let fields = requests::validate(&input, Rules::FormUpdate(meetup.id), upload.logo.as_ref()).await?;
    rate_limit::hit(&key, limit).await?;

    let previous_slug = meetup.slug.clone();
    meetups::save(&mut meetup, &fields, &user).await?;
    if let Some(logo) = &upload.logo {
        let owner = MorphType::of::<Meetup>();
        crate::media::clear(owner, meetup.id, "logo").await?;
        crate::media::add(owner, meetup.id, "logo", &meetup.name, logo).await?;
    }

    let redirect =
        Redirect::to(edit_url(&country, &meetup)).with("status", trans("Meetup erfolgreich aktualisiert!").await?);
    if meetup.slug == previous_slug {
        return Ok(redirect);
    }
    let slug_status = trans_with(
        "Neue Adresse gespeichert. Links auf die alte Adresse /meetup/:old leiten automatisch hierher weiter.",
        &[("old", &previous_slug)],
    )
    .await?;

    Ok(redirect.with("slug_status", slug_status))
}

pub(super) fn edit_url(country: &str, meetup: &Meetup) -> String {
    url::to(&format!("{country}/meetup-edit/{}", meetup.id))
}

/// `leaders()` as the edit page lists them: the creator first, each under their display name.
async fn leader_rows(meetup: &Meetup) -> laravel::Result<Vec<LeaderRow>> {
    let anonymous = trans("Anonym").await?;
    let mut rows = Vec::new();
    for leader in meetup.leader_list().await? {
        rows.push(LeaderRow {
            avatar: leader.profile_photo_url().await?,
            is_creator: meetup.created_by == Some(leader.id),
            id: leader.id,
            name: leader.display_name().unwrap_or_else(|| anonymous.clone()),
            nostr: leader.nostr,
        });
    }

    Ok(rows)
}

async fn render(
    request: &Request,
    page: SeoPage,
    meetup: Option<FormMeetup>,
    form: FormValues,
    urls: FormUrls,
    leaders: Option<Vec<LeaderRow>>,
    slug: Option<SlugField>,
) -> laravel::Result<Page> {
    let visit = Visit::of(request).await?;
    let cities = City::query()
        .with(City::country)
        .order_by(City::name)
        .get()
        .await?
        .into_iter()
        .map(|city| CityOption {
            id: city.id,
            label: format!("{} ({})", city.name, city.country.name),
        })
        .collect::<Vec<_>>();
    let countries = Country::query()
        .order_by(Country::name)
        .get()
        .await?
        .into_iter()
        .map(|country| CountryOption {
            id: country.id,
            flag: url::to(&format!(
                "vendor/blade-flags/country-{}.svg",
                country.code.to_lowercase()
            )),
            name: country.name,
        })
        .collect::<Vec<_>>();
    // The dialog's new city, picked in the form once the page comes back.
    let created_city = request
        .session()
        .ok()
        .and_then(|session| session.get::<i64>("created_city_id"));
    let leader_status = request
        .session()
        .ok()
        .and_then(|session| session.get::<String>("leader_status"));
    // A pick whose name the country already has, waiting for `confirmDuplicateCity`.
    let city_duplicates = request
        .session()
        .ok()
        .and_then(|session| session.get::<Value>("city_duplicates"));

    Ok(inertia::render(
        "Meetups/Form",
        props! {
            seo => Seo::new(&visit, page).await?,
            meetup => meetup,
            form => form,
            cities => cities,
            countries => countries,
            createdCityId => created_city,
            cityDuplicates => city_duplicates,
            leaders => leaders,
            leaderStatus => leader_status,
            slug => slug,
            urls => urls,
        },
    ))
}
