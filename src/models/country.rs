use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

#[model]
pub struct Country {
    pub id: i64,
    pub name: String,
    /// The lowercase ISO code that the PHP app also uses as the route key.
    pub code: String,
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
