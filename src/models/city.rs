use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Country, Region};

#[model]
pub struct City {
    pub id: i64,
    pub country_id: i64,
    pub region_id: Option<i64>,
    pub name: String,
    pub slug: String,
    pub longitude: f64,
    pub latitude: f64,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub country: BelongsTo<Country>,
    #[belongs_to]
    pub region: BelongsTo<Option<Region>>,
}

#[factory(City)]
pub struct CityFactory;

impl CityFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<City> {
        create!(City {
            country: Country::factory(),
            name: fake.city(),
            slug: fake.unique().slug(),
            longitude: fake.float(-180.0..180.0),
            latitude: fake.float(-90.0..90.0),
        })
    }
}
