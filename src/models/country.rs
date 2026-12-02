use laravel::db::Json;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use crate::php;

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

/// The PHP app's `HasOsmReference` links.
impl Country {
    pub fn osm_url(&self) -> Option<String> {
        let osm_type = php::truthy(self.osm_type.as_deref())?;
        let osm_id = self.osm_id.filter(|osm_id| *osm_id != 0)?;

        Some(format!("https://www.openstreetmap.org/{osm_type}/{osm_id}"))
    }

    pub fn wikidata_url(&self) -> Option<String> {
        let wikidata = php::truthy(self.wikidata.as_deref())?;

        Some(format!("https://www.wikidata.org/wiki/{wikidata}"))
    }

    /// OSM stores the article as `language:Title`; without both parts there is no link.
    pub fn wikipedia_url(&self) -> Option<String> {
        let (language, title) = self.wikipedia.as_deref()?.split_once(':')?;
        let (language, title) = (php::trim(language), php::trim(title));

        if language.is_empty() || title.is_empty() {
            return None;
        }

        Some(format!(
            "https://{}.wikipedia.org/wiki/{}",
            php::rawurlencode(language),
            php::rawurlencode(&title.replace(' ', "_")),
        ))
    }
}
