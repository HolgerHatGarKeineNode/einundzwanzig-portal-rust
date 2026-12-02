//! Rows that belong to a user's sign-in history: LNURL login challenges, the linked Twitter
//! account, and the audit trail of merged duplicate accounts.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::User;

/// An LNURL-auth challenge (`k1`) that a wallet signed for the user.
#[model]
pub struct LoginKey {
    pub id: i64,
    pub k1: String,
    pub user_id: i64,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

#[model]
pub struct TwitterAccount {
    pub id: i64,
    pub twitter_id: String,
    pub nickname: String,
    #[serde(skip)]
    pub token: Option<String>,
    #[serde(skip)]
    pub refresh_token: Option<String>,
    pub expires_in: i32,
    pub data: serde_json::Value,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

/// The record of merging a duplicate user (`loser`) into the account that survives it.
#[model]
pub struct MergeAudit {
    pub id: i64,
    pub survivor_id: i64,
    pub loser_id: Option<i64>,
    pub direction: String,
    pub verified_identity: String,
    pub loser_snapshot: serde_json::Value,
    pub moved_counts: serde_json::Value,
    pub actor_id: Option<i64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "survivor_id")]
    pub survivor: BelongsTo<User>,
}

#[factory(LoginKey)]
pub struct LoginKeyFactory;

impl LoginKeyFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<LoginKey> {
        create!(LoginKey {
            k1: fake.alphanumeric(64),
            user_id: fake.number(1..=1000),
        })
    }
}
