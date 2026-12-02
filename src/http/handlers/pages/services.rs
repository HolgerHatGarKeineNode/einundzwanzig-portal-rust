//! `services.index` and `services.landingpage`: the self-hosted services.

use laravel::inertia::{self, Page};
use laravel::pagination::Paginator;
use laravel::prelude::*;
use serde::Serialize;
use serde_json::Value;

use crate::http::pages::{self, LocalMoment, Seo, Visit, seo};
use crate::models::{SelfHostedService, SelfHostedServicePolicy, SelfHostedServiceType, User};

const PER_PAGE: u64 = 15;

/// `?search=` and `?type=`, the URL form of the PHP component's `$search` and `$typeFilter`.
#[laravel::query]
pub struct ServiceQuery {
    search: Option<Value>,
    #[serde(rename = "type")]
    kind: Option<Value>,
}

impl ServiceQuery {
    /// An unknown type filters nothing, as an unknown chip could not have been picked.
    fn kind(&self) -> Option<SelfHostedServiceType> {
        serde_json::from_value(Value::String(crate::php::query_string(self.kind.as_ref()))).ok()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ServicesIndex {
    seo: Seo,
    services: Paginator<ServiceRow>,
    search: String,
    selected_type: Option<SelfHostedServiceType>,
    create_url: Option<String>,
}

#[derive(Serialize)]
struct Access {
    url_clearnet: Option<String>,
    url_onion: Option<String>,
    url_i2p: Option<String>,
    url_pkdns: Option<String>,
    ip: Option<String>,
}

#[derive(Serialize)]
struct Creator {
    name: String,
    profile_photo_url: String,
    nostr: Option<String>,
}

#[derive(Serialize)]
struct ServiceRow {
    #[serde(flatten)]
    access: Access,
    id: i64,
    name: String,
    url: String,
    #[serde(rename = "type")]
    kind: SelfHostedServiceType,
    created_by: Option<Creator>,
    created_at: Option<LocalMoment>,
    updated_at: Option<LocalMoment>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ServicesLandingpage {
    seo: Seo,
    service: LandingService,
    edit_url: Option<String>,
    delete_url: Option<String>,
    index_url: String,
}

#[derive(Serialize)]
struct LandingService {
    #[serde(flatten)]
    access: Access,
    id: i64,
    name: String,
    #[serde(rename = "type")]
    kind: SelfHostedServiceType,
    intro: Option<String>,
    contact: Option<String>,
    created_by: Option<Creator>,
    created_at: Option<LocalMoment>,
    updated_at: Option<LocalMoment>,
}

pub async fn index(Query(query): Query<ServiceQuery>, request: Request) -> laravel::Result<Page> {
    let visit = Visit::of(&request).await?;
    let search = crate::php::query_string(query.search.as_ref());
    let selected_type = query.kind();

    let mut services = SelfHostedService::query().with(SelfHostedService::creator);
    if let Some(pattern) = pages::like_pattern(&search) {
        services = services.filter(SelfHostedService::name.like(pattern));
    }
    if let Some(kind) = selected_type {
        services = services.filter(SelfHostedService::kind.eq(kind));
    }
    let page = services
        .order_by(SelfHostedService::name.asc())
        .order_by(SelfHostedService::id.asc())
        .paginate(PER_PAGE)
        .await?
        .with_query_string();
    let mut rows = Vec::with_capacity(page.items().len());
    for service in page.items() {
        rows.push(ServiceRow {
            access: Access::of(service),
            id: service.id,
            name: service.name.clone(),
            url: visit.url(&format!("service/{}", service.slug)),
            kind: service.kind,
            created_by: creator(service).await?,
            created_at: service.created_at.map(LocalMoment::of),
            updated_at: edited_at(service),
        });
    }

    Ok(inertia::render(
        "Services/Index",
        ServicesIndex {
            seo: Seo::new(&visit, seo::SERVICES_INDEX).await?,
            services: pages::with_rows(page, rows),
            search,
            selected_type,
            create_url: visit.signed_in_url("service-create"),
        },
    ))
}

pub async fn show(mut self_hosted_service: SelfHostedService, request: Request) -> laravel::Result<Page> {
    let visit = Visit::of(&request).await?;
    let service = &mut self_hosted_service;
    service.load(SelfHostedService::creator).await?;
    let may_update = request.can(SelfHostedServicePolicy::update, service).await?;

    Ok(inertia::render(
        "Services/Landingpage",
        ServicesLandingpage {
            // The PHP page started from the meetup landing page's head, not its own.
            seo: Seo::new(&visit, seo::MEETUPS_LANDINGPAGE)
                .await?
                .about(&service.name, service.intro.as_deref()),
            edit_url: may_update.then(|| visit.url(&format!("service-edit/{}", service.id))),
            // The PHP page deleted through a Livewire action; its route comes with the service
            // writes in P5, and until then nobody gets a button that cannot work.
            delete_url: None,
            index_url: visit.url("services"),
            service: LandingService {
                access: Access::of(service),
                id: service.id,
                name: service.name.clone(),
                kind: service.kind,
                intro: service.intro.clone(),
                contact: service.contact.clone(),
                created_by: creator(service).await?,
                created_at: service.created_at.map(LocalMoment::of),
                updated_at: edited_at(service),
            },
        },
    ))
}

impl Access {
    fn of(service: &SelfHostedService) -> Self {
        Self {
            url_clearnet: service.url_clearnet.clone(),
            url_onion: service.url_onion.clone(),
            url_i2p: service.url_i2p.clone(),
            url_pkdns: service.url_pkdns.clone(),
            ip: service.ip.clone(),
        }
    }
}

/// The creator, unless the entry is anonymous or the account is gone.
async fn creator(service: &SelfHostedService) -> laravel::Result<Option<Creator>> {
    let user: Option<&User> = service.creator.as_ref().filter(|_| !service.anon);

    Ok(match user {
        Some(user) => Some(Creator {
            name: user.name.clone(),
            profile_photo_url: user.profile_photo_url().await?,
            nostr: user.nostr.clone(),
        }),
        None => None,
    })
}

/// `updated_at`, only when it differs from `created_at`, as the second line showed.
fn edited_at(service: &SelfHostedService) -> Option<LocalMoment> {
    service
        .updated_at
        .filter(|updated| Some(*updated) != service.created_at)
        .map(LocalMoment::of)
}
