use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::Country;

#[model]
pub struct Region {
    pub id: i64,
    pub country_id: i64,
    pub code: String,
    pub name: String,
    pub slug: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub country: BelongsTo<Country>,
}
