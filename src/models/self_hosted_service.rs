use laravel::Enum;
use laravel::auth::policy;
use laravel::model::{BelongsTo, Faker, IntoCreate, MorphOne, MorphToMany, create, factory, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Media, Tag, Tagging, User};

/// The PHP app's `App\Enums\SelfHostedServiceType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SelfHostedServiceType {
    Alby,
    BtcpayServer,
    ElectrumFulcrumServer,
    LnbitsServer,
    Mempool,
    NostrBlossomServer,
    NostrClient,
    NostrRelayServer,
    PkarrDnsServer,
    Other,
}

#[model(morph = "App\\Models\\SelfHostedService")]
pub struct SelfHostedService {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub intro: Option<String>,
    pub url_clearnet: Option<String>,
    pub url_onion: Option<String>,
    pub url_i2p: Option<String>,
    pub url_pkdns: Option<String>,
    #[column("type")]
    pub kind: SelfHostedServiceType,
    pub contact: Option<String>,
    pub ip: Option<String>,
    /// Listed without the creator's name.
    #[default]
    pub anon: bool,
    pub created_by: Option<i64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "created_by")]
    pub creator: BelongsTo<Option<User>>,
    #[morph_to_many(Tagging::taggable)]
    pub tags: MorphToMany<Tag>,
    #[morph_one(Media::model, oldest_of_many = Media::order_column, filter = Media::collection_name.eq("logo"))]
    pub logo: MorphOne<Option<Media>>,
}

pub struct SelfHostedServicePolicy;

#[policy]
impl SelfHostedServicePolicy {
    pub fn view_any(_: &User) -> bool {
        true
    }

    pub async fn view(user: &User, service: &SelfHostedService) -> laravel::Result<bool> {
        user.owns(service.created_by).await
    }

    pub fn create(_: &User) -> bool {
        true
    }

    pub async fn update(user: &User, service: &SelfHostedService) -> laravel::Result<bool> {
        user.owns(service.created_by).await
    }

    pub async fn delete(user: &User, service: &SelfHostedService) -> laravel::Result<bool> {
        user.owns(service.created_by).await
    }
}

#[factory(SelfHostedService)]
pub struct SelfHostedServiceFactory;

impl SelfHostedServiceFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<SelfHostedService> {
        create!(SelfHostedService {
            name: fake.company(),
            slug: fake.unique().slug(),
            kind: SelfHostedServiceType::Mempool,
        })
    }
}
