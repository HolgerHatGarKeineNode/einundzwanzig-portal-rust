use laravel::db::Json;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

#[model]
pub struct Country {
    pub id: i64,
    pub name: String,
    /// The lowercase ISO code that the PHP app also uses as the route key.
    pub code: String,
    #[default]
    pub language_codes: Json<Vec<String>>,
    pub english_name: Option<String>,
    pub longitude: Option<f64>,
    pub latitude: Option<f64>,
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
}

#[factory(Country)]
pub struct CountryFactory;

impl CountryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Country> {
        create!(Country {
            name: fake.country(),
            code: fake.country_code().to_lowercase(),
        })
    }
}
