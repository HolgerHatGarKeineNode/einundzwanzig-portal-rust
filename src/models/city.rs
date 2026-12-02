use laravel::auth::policy;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use crate::models::{Country, Region, User};

#[model]
pub struct City {
    pub id: i64,
    pub country_id: i64,
    pub region_id: Option<i64>,
    pub name: String,
    pub slug: String,
    pub longitude: f64,
    pub latitude: f64,
    pub created_by: Option<i64>,
    pub osm_relation: Option<serde_json::Value>,
    pub simplified_geojson: Option<serde_json::Value>,
    pub population: Option<i64>,
    pub population_date: Option<String>,
    pub osm_type: Option<String>,
    pub osm_id: Option<i64>,
    pub osm_name: Option<String>,
    pub osm_address: Option<String>,
    pub osm_lat: Option<Decimal>,
    pub osm_lon: Option<Decimal>,
    pub wikidata: Option<String>,
    pub wikipedia: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "created_by")]
    pub creator: BelongsTo<Option<User>>,
    #[belongs_to]
    pub country: BelongsTo<Country>,
    #[belongs_to]
    pub region: BelongsTo<Option<Region>>,
}

/// A city is reference data: anyone signed in may enrich it, but only its creator or a city
/// steward may change the identity fields (name, country, region, population and its date).
pub struct CityPolicy;

#[policy]
impl CityPolicy {
    pub fn view_any(_: &User) -> bool {
        true
    }

    pub async fn view(user: &User, city: &City) -> laravel::Result<bool> {
        user.owns(city.created_by).await
    }

    pub fn create(_: &User) -> bool {
        true
    }

    pub fn update(_: &User, _: &City) -> bool {
        true
    }

    pub async fn update_identity(user: &User, city: &City) -> laravel::Result<bool> {
        Ok(user.owns(city.created_by).await? || user.manages_all_cities().await?)
    }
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
