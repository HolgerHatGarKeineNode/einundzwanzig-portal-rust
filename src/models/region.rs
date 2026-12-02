use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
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

#[factory(Region)]
pub struct RegionFactory;

impl RegionFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Region> {
        create!(Region {
            country: Country::factory(),
            code: fake.unique().alphanumeric(2).to_lowercase(),
            name: fake.state(),
            slug: fake.unique().slug(),
        })
    }
}
