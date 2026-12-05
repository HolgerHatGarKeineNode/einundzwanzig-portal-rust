//! What the public Inertia pages share: the visit they render for, the SEO head, dates in the
//! viewer's timezone, the choosers of the page shell and the meetup calendar picker.

pub mod calendar;
pub mod choosers;
pub mod markdown;
mod moment;
pub mod seo;

use laravel::db::{self, Condition};
use laravel::pagination::Paginator;
use laravel::prelude::*;
use serde::Serialize;
use serde_json::Value;

pub use moment::LocalMoment;
pub use seo::Seo;

use crate::localization::Domain;
use crate::localization::languages::FALLBACK_LANG_COUNTRY;
use crate::models::{Country, CourseEvent, Media, MeetupEvent, Region, User};

/// The request a page renders for, as the PHP components read it in `mount()`.
pub struct Visit {
    /// `request()->route('country', config('app.domain_country'))`: the segment as typed, so
    /// `/DE/meetups` links on with `DE`.
    pub country: String,
    pub user: Option<User>,
    /// The session's `lang_country`, `de-DE` style.
    pub lang_country: String,
    /// The path without the query string, for the canonical URL.
    path: String,
    country_in_path: bool,
    region: Option<String>,
}

impl Visit {
    pub async fn of(request: &Request) -> laravel::Result<Self> {
        let session = request.session()?;

        Ok(Self {
            country: request
                .route("country")
                .map_or_else(|| Domain::current().country, str::to_owned),
            user: request.user::<User>().await?,
            lang_country: session
                .get::<String>("lang_country")
                .unwrap_or_else(|| FALLBACK_LANG_COUNTRY.to_owned()),
            path: request.path().to_owned(),
            country_in_path: request.route("country").is_some(),
            region: request.route("region").map(str::to_owned),
        })
    }

    /// `route_with_country`: an absolute URL under the URL's country, else the chosen language's.
    pub fn url(&self, path: &str) -> String {
        crate::http::url::to(&format!("{}/{path}", crate::php::route_parameter(&self.link_country())))
    }

    /// The country `route_with_country` and `country_or_region_route` link to.
    pub fn link_country(&self) -> String {
        if self.country_in_path {
            self.country.clone()
        } else {
            self.session_country()
        }
    }

    /// The same, only for a signed-in viewer, as the `@auth` buttons were.
    pub fn signed_in_url(&self, path: &str) -> Option<String> {
        self.user.as_ref().map(|_| self.url(path))
    }

    /// `str(session('lang_country'))->after('-')->lower()`: the country of the chosen language,
    /// which pages without a `{country}` segment link to.
    pub fn session_country(&self) -> String {
        self.lang_country
            .split_once('-')
            .map_or(self.lang_country.as_str(), |(_, country)| country)
            .to_lowercase()
    }

    /// `Region::fromRouteOrFail`: the region in the URL, a 404 when the country has no such region,
    /// and `None` on a page without a region segment.
    pub async fn region(&self) -> laravel::Result<Option<Region>> {
        let Some(code) = &self.region else {
            return Ok(None);
        };
        // `RegionRoutes::SEGMENT_PATTERN`: any other segment matched no route.
        let valid = (1..=3).contains(&code.len())
            && code
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit());
        if !valid {
            return Err(laravel::abort(404));
        }

        Region::query()
            .has_where(Region::country, country_is(&self.country))
            .filter(Region::code.eq(code))
            .first()
            .await?
            .map(Some)
            .ok_or_else(|| laravel::abort(404))
    }

    /// The region segment, only on a page whose route has one.
    pub fn region_code(&self) -> Option<&str> {
        self.region.as_deref()
    }

    fn canonical(&self) -> String {
        crate::http::url::to(&self.path)
    }
}

/// A user as the pages show one: the signed-in viewer, an attendee.
#[derive(Serialize)]
pub struct UserCard {
    id: i64,
    name: String,
    profile_photo_url: String,
}

impl UserCard {
    pub async fn of(user: &User) -> laravel::Result<Self> {
        Ok(Self {
            id: user.id,
            name: user.name.clone(),
            profile_photo_url: user.profile_photo_url().await?,
        })
    }

    /// Someone else's card, under their display name: never an e-mail address, a key shortened.
    pub async fn of_other(user: &User, anonymous: &str) -> laravel::Result<Self> {
        Ok(Self {
            name: user.display_name().unwrap_or_else(|| anonymous.to_owned()),
            ..Self::of(user).await?
        })
    }
}

/// The signed-in viewer as the shell's user menu shows them: the card, and the npub to copy.
#[derive(Serialize)]
pub struct AuthUser {
    #[serde(flatten)]
    card: UserCard,
    npub: Option<String>,
    short_npub: Option<String>,
}

impl AuthUser {
    pub async fn of(user: &User) -> laravel::Result<Self> {
        Ok(Self {
            card: UserCard::of(user).await?,
            npub: user.npub().map(str::to_owned),
            short_npub: user.short_npub(),
        })
    }
}

/// `OsmPlace`: the place fields a meetup or course date carries.
#[derive(Serialize)]
pub struct OsmPlace {
    location: Option<String>,
    osm_type: Option<String>,
    osm_id: Option<i64>,
    osm_name: Option<String>,
    osm_address: Option<String>,
}

impl OsmPlace {
    pub fn of_meetup_date(event: &MeetupEvent) -> Self {
        Self {
            location: event.location.clone(),
            osm_type: event.osm_type.clone(),
            osm_id: event.osm_id,
            osm_name: event.osm_name.clone(),
            osm_address: event.osm_address.clone(),
        }
    }

    pub fn of_course_date(event: &CourseEvent) -> Self {
        Self {
            location: event.location.clone(),
            osm_type: event.osm_type.clone(),
            osm_id: event.osm_id,
            osm_name: event.osm_name.clone(),
            osm_address: event.osm_address.clone(),
        }
    }
}

/// `getFirstMediaUrl(<collection>, 'thumb')` of a loaded single-file collection: the thumb, else
/// the original file while no thumb was generated; `None` lets the page show the portal mark.
pub async fn thumb(media: &Option<Media>) -> laravel::Result<Option<String>> {
    match media {
        Some(media) => Ok(Some(media.conversion_url_or_original("thumb").await?)),
        None => Ok(None),
    }
}

/// `Country::scopeMatchingCode`: the country whose code equals `code`, ignoring case.
pub fn country_is(code: &str) -> Condition {
    let code = code.to_lowercase();
    db::raw!("lower(countries.code) = {code}").into()
}

/// The `{country:code}` binding of the PHP routes: the URL's country segment, and an unknown code
/// is not found.
pub async fn existing_country(request: &Request) -> laravel::Result<String> {
    let country = request.route("country").unwrap_or_default().to_owned();
    if !Country::query().filter(country_is(&country)).exists().await? {
        return Err(laravel::abort(404));
    }

    Ok(country)
}

/// The query string of a list page: `?search=` filters it, as the PHP components' `$search`.
#[laravel::query]
pub struct ListQuery {
    search: Option<Value>,
}

impl ListQuery {
    pub fn search(&self) -> String {
        crate::php::query_string(self.search.as_ref())
    }
}

/// The page with its items replaced by `rows`, built one per item in order, for rows that need
/// queries of their own (`Paginator::map` takes only a synchronous closure).
pub fn with_rows<T, U>(page: Paginator<T>, rows: Vec<U>) -> Paginator<U> {
    assert_eq!(rows.len(), page.items().len(), "one row per item");
    let mut rows = rows.into_iter();

    page.map(|_| rows.next().expect("one row per item"))
}

/// `->when($this->search, fn ($q) => $q->whereLike($column, '%'.$this->search.'%'))`: the pattern,
/// or `None` for a term PHP finds falsy (`""`, `"0"`). PHP doesn't escape `%` or `_` either.
pub fn like_pattern(search: &str) -> Option<String> {
    crate::php::truthy(Some(search)).map(|search| format!("%{search}%"))
}
