use laravel::db::Json;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::User;

/// One change to a public API resource, the source of webhook deliveries and the change feed.
#[model]
pub struct ApiChange {
    pub id: i64,
    pub resource: String,
    pub resource_id: i64,
    pub action: String,
    pub country_code: Option<String>,
    pub city_id: Option<i64>,
    pub payload: serde_json::Value,
    pub occurred_at: Timestamp,
    pub user_id: Option<i64>,
}

#[model]
pub struct WebhookSubscription {
    pub id: i64,
    pub user_id: i64,
    pub url: String,
    /// Laravel's `encrypted` cast under the PHP app's `APP_KEY`, kept as the stored ciphertext.
    #[serde(skip)]
    pub secret: String,
    pub resources: Json<Vec<String>>,
    #[default]
    pub reveal_secret: bool,
    pub approved_at: Option<Timestamp>,
    pub rejected_at: Option<Timestamp>,
    #[default]
    pub active: bool,
    #[default]
    pub consecutive_failures: i32,
    pub disabled_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

#[model]
pub struct WebhookDelivery {
    pub id: i64,
    pub subscription_id: i64,
    pub api_change_id: Option<i64>,
    pub payload: serde_json::Value,
    #[default]
    pub attempts: i16,
    pub last_response_code: Option<i16>,
    pub delivered_at: Option<Timestamp>,
    pub failed_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "subscription_id")]
    pub subscription: BelongsTo<WebhookSubscription>,
}

#[factory(ApiChange)]
pub struct ApiChangeFactory;

impl ApiChangeFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ApiChange> {
        create!(ApiChange {
            resource: "meetups",
            resource_id: fake.number(1..=1000),
            action: "updated",
            payload: serde_json::json!({}),
            occurred_at: laravel::now(),
        })
    }
}

#[factory(WebhookSubscription)]
pub struct WebhookSubscriptionFactory;

impl WebhookSubscriptionFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<WebhookSubscription> {
        create!(WebhookSubscription {
            user: User::factory(),
            url: fake.url(),
            secret: fake.alphanumeric(40),
            resources: Json(vec!["meetups".to_owned()]),
        })
    }
}

#[factory(WebhookDelivery)]
pub struct WebhookDeliveryFactory;

impl WebhookDeliveryFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<WebhookDelivery> {
        create!(WebhookDelivery {
            subscription: WebhookSubscription::factory(),
            payload: serde_json::json!({}),
        })
    }
}
