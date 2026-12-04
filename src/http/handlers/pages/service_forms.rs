//! `services.create`, `services.edit` and the landing page's `delete()`: the PHP app's
//! `ServiceForm` and the two Livewire pages around it.

use laravel::inertia::{self, Page, props};
use laravel::model::MorphType;
use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::http::pages::{Seo, Visit, existing_country, seo};
use crate::http::url;
use crate::localization::trans;
use crate::models::{Media, SelfHostedService, SelfHostedServicePolicy, SelfHostedServiceType, User};
use crate::php::validate::{Rule, Validator, integer};

/// The form's fields, named as the PHP form's public properties.
#[derive(Default, Serialize)]
struct FormValues {
    name: String,
    #[serde(rename = "type")]
    kind: Option<SelfHostedServiceType>,
    intro: Option<String>,
    url_clearnet: Option<String>,
    url_onion: Option<String>,
    url_i2p: Option<String>,
    url_pkdns: Option<String>,
    ip: Option<String>,
    contact: Option<String>,
    anonymous: bool,
}

impl FormValues {
    /// `ServiceForm::setService()`.
    fn of(service: &SelfHostedService) -> Self {
        Self {
            name: service.name.clone(),
            kind: Some(service.kind),
            intro: service.intro.clone(),
            url_clearnet: service.url_clearnet.clone(),
            url_onion: service.url_onion.clone(),
            url_i2p: service.url_i2p.clone(),
            url_pkdns: service.url_pkdns.clone(),
            ip: service.ip.clone(),
            contact: service.contact.clone(),
            anonymous: service.anon,
        }
    }
}

#[derive(Serialize)]
struct FormService {
    id: i64,
    name: String,
}

#[derive(Serialize)]
struct FormUrls {
    submit: String,
    cancel: String,
}

/// What `store()` and `update()` write, validated.
struct Saved {
    name: String,
    kind: SelfHostedServiceType,
    intro: Option<String>,
    url_clearnet: Option<String>,
    url_onion: Option<String>,
    url_i2p: Option<String>,
    url_pkdns: Option<String>,
    ip: Option<String>,
    contact: Option<String>,
    anon: bool,
}

pub async fn create(Authenticated(_user): Authenticated<User>, request: Request) -> laravel::Result<Page> {
    let list = url::to(&format!("{}/services", existing_country(&request).await?));
    let urls = FormUrls {
        submit: list.clone(),
        cancel: list,
    };

    render(&request, None, FormValues::default(), urls, seo::SERVICES_CREATE).await
}

pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let country = existing_country(&request).await?;
    let input = crate::http::requests::input(&request);
    let Some(saved) = validate(&input).await? else {
        return Ok(Redirect::to(url::to(&format!("{country}/service-create"))));
    };

    let slug = crate::php::slug::unique(&saved.name, |slug| async move {
        SelfHostedService::query()
            .filter(SelfHostedService::slug.eq(slug))
            .exists()
            .await
    })
    .await?;
    SelfHostedService::create()
        .name(saved.name)
        .slug(slug)
        .kind(saved.kind)
        .intro(saved.intro)
        .url_clearnet(saved.url_clearnet)
        .url_onion(saved.url_onion)
        .url_i2p(saved.url_i2p)
        .url_pkdns(saved.url_pkdns)
        .ip(saved.ip)
        .contact(saved.contact)
        .anon(saved.anon)
        .created_by(Some(user.id))
        .await?;

    Ok(Redirect::to(url::to(&format!("{country}/services")))
        .with("status", trans("Service erfolgreich erstellt!").await?))
}

pub async fn edit(
    Authenticated(user): Authenticated<User>,
    self_hosted_service: SelfHostedService,
    request: Request,
) -> laravel::Result<Page> {
    let country = existing_country(&request).await?;
    let service = self_hosted_service;
    authorize(SelfHostedServicePolicy::update(&user, &service).await?)?;

    let form = FormValues::of(&service);
    let urls = FormUrls {
        submit: url::to(&format!("{country}/service-edit/{}", service.id)),
        cancel: url::to(&format!("{country}/service/{}", service.slug)),
    };
    let heading = FormService {
        id: service.id,
        name: service.name.clone(),
    };

    render(&request, Some(heading), form, urls, seo::SERVICES_EDIT).await
}

/// `save()` on the edit page: the PHP page stayed where it was, with the flash above the form. A
/// field the request leaves out keeps its stored value, as the Livewire form held the service and
/// sent only what changed.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    self_hosted_service: SelfHostedService,
    request: Request,
) -> laravel::Result<Redirect> {
    let country = existing_country(&request).await?;
    let mut service = self_hosted_service;
    authorize(SelfHostedServicePolicy::update(&user, &service).await?)?;
    let back = url::to(&format!("{country}/service-edit/{}", service.id));
    let mut input = match serde_json::to_value(FormValues::of(&service))? {
        Value::Object(stored) => stored,
        _ => Map::new(),
    };
    input.extend(crate::http::requests::input(&request));
    let Some(saved) = validate(&input).await? else {
        return Ok(Redirect::to(back));
    };

    service
        .update()
        .name(saved.name)
        .kind(saved.kind)
        .intro(saved.intro)
        .url_clearnet(saved.url_clearnet)
        .url_onion(saved.url_onion)
        .url_i2p(saved.url_i2p)
        .url_pkdns(saved.url_pkdns)
        .ip(saved.ip)
        .contact(saved.contact)
        .anon(saved.anon)
        .await?;

    Ok(Redirect::to(back).with("status", trans("Service erfolgreich aktualisiert!").await?))
}

/// The landing page's `delete()`. `HasTags` unlinks the tags and `InteractsWithMedia` removes the
/// logo with the service.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    self_hosted_service: SelfHostedService,
    request: Request,
) -> laravel::Result<Redirect> {
    let country = existing_country(&request).await?;
    let service = self_hosted_service;
    authorize(SelfHostedServicePolicy::delete(&user, &service).await?)?;

    let tags: Vec<i64> = service.tags().query().get().await?.iter().map(|tag| tag.id).collect();
    if !tags.is_empty() {
        service.tags().detach(tags).await?;
    }
    let media = Media::query()
        .filter(Media::model_type.eq(MorphType::of::<SelfHostedService>()) & Media::model_id.eq(service.id))
        .get()
        .await?;
    for media in media {
        crate::media::remove(media).await?;
    }
    service.delete().await?;

    Ok(Redirect::to(url::to(&format!("{country}/services")))
        .with("status", trans("Service erfolgreich gelöscht!").await?))
}

fn authorize(allowed: bool) -> laravel::Result<()> {
    if allowed { Ok(()) } else { Err(laravel::abort(403)) }
}

async fn render(
    request: &Request,
    service: Option<FormService>,
    form: FormValues,
    urls: FormUrls,
    page: seo::SeoPage,
) -> laravel::Result<Page> {
    let visit = Visit::of(request).await?;

    Ok(inertia::render(
        "Services/Form",
        props! {
            seo => Seo::new(&visit, page).await?,
            service => service,
            form => form,
            urls => urls,
        },
    ))
}

/// `ServiceForm::rules()`, then `validateAtLeastOneUrl()`. `None` is the PHP form's silent
/// failure: that check adds its error and then throws a `ValidationException` built from an empty
/// validator, so Livewire answered without an error and saved nothing.
async fn validate(input: &Map<String, Value>) -> laravel::Result<Option<Saved>> {
    // The PHP form read `type` into the enum before any rule ran: an unknown value was a 500.
    let kind = match input.get("type") {
        None | Some(Value::Null) => None,
        Some(value) => match serde_json::from_value::<SelfHostedServiceType>(value.clone()) {
            Ok(kind) => Some(kind),
            Err(_) => return Err(laravel::abort(500)),
        },
    };

    let mut validator = Validator::new(input);
    validator
        .check("name", &[Rule::Required, Rule::String, Rule::Max(255)])
        .await?;
    validator.check("type", &[Rule::Required]).await?;
    validator.check("intro", &[Rule::Nullable, Rule::String]).await?;
    validator
        .check("url_clearnet", &[Rule::Nullable, Rule::Url, Rule::Max(2048)])
        .await?;
    for field in ["url_onion", "url_i2p", "url_pkdns"] {
        validator
            .check(field, &[Rule::Nullable, Rule::String, Rule::Max(2048)])
            .await?;
    }
    validator
        .check("ip", &[Rule::Nullable, Rule::Ip, Rule::Max(45)])
        .await?;
    validator.check("contact", &[Rule::Nullable, Rule::String]).await?;
    validator.check("anonymous", &[Rule::Boolean]).await?;
    validator.finish()?;

    let text = |field: &str| input.get(field).and_then(Value::as_str).map(str::to_owned);
    let saved = Saved {
        name: text("name").unwrap_or_default(),
        kind: kind.expect("`type` is required"),
        intro: text("intro"),
        url_clearnet: text("url_clearnet"),
        url_onion: text("url_onion"),
        url_i2p: text("url_i2p"),
        url_pkdns: text("url_pkdns"),
        ip: text("ip"),
        contact: text("contact"),
        anon: integer(input.get("anonymous")) == Some(1),
    };
    let addresses = [
        &saved.url_clearnet,
        &saved.url_onion,
        &saved.url_i2p,
        &saved.url_pkdns,
        &saved.ip,
    ];

    Ok(addresses
        .iter()
        .any(|address| !php_empty(address.as_deref()))
        .then_some(saved))
}

/// PHP's `empty()` of a string property: `null`, `""` and `"0"`.
fn php_empty(value: Option<&str>) -> bool {
    matches!(value, None | Some("" | "0"))
}
