use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("countries", |table| {
            table.id();
            table.string("name");
            table.string("code");
            table.json("language_codes").default("[]");
            table.timestamps().precision(0);
            table.string("english_name").nullable();
            table.double("longitude").nullable();
            table.double("latitude").nullable();
            table.string("osm_type").length(16).nullable();
            table.big_integer("osm_id").nullable();
            table.string("osm_name").nullable();
            table.string("osm_address").nullable();
            table.decimal("osm_lat", 10, 7).nullable();
            table.decimal("osm_lon", 10, 7).nullable();
            table.string("wikidata").length(32).nullable();
            table.string("wikipedia").nullable();

            table.index(["name", "code", "longitude", "latitude"]);
            table.index(["osm_type", "osm_id"]);
        })
        .await?;

    tx.schema()
        .create("regions", |table| {
            table.id();
            table
                .big_integer("country_id")
                .references("countries")
                .cascade_on_update()
                .cascade_on_delete();
            table.string("code").length(10);
            table.string("name");
            table.string("slug");
            table.timestamps().precision(0);

            table.unique(["country_id", "code"]);
            table.unique(["country_id", "slug"]);
        })
        .await?;

    tx.schema()
        .create("cities", |table| {
            table.id();
            table
                .big_integer("country_id")
                .references("countries")
                .cascade_on_update()
                .cascade_on_delete();
            table.string("name");
            table.string("slug").unique();
            table.timestamps().precision(0);
            table.double("longitude");
            table.double("latitude");
            table
                .big_integer("created_by")
                .nullable()
                .references("users")
                .cascade_on_update()
                .null_on_delete();
            table.json("osm_relation").nullable();
            table.json("simplified_geojson").nullable();
            table.big_integer("population").nullable();
            table.string("population_date").nullable();
            table
                .big_integer("region_id")
                .nullable()
                .references("regions")
                .null_on_delete();
            table.string("osm_type").length(16).nullable();
            table.big_integer("osm_id").nullable();
            table.string("osm_name").nullable();
            table.string("osm_address").nullable();
            table.decimal("osm_lat", 10, 7).nullable();
            table.decimal("osm_lon", 10, 7).nullable();
            table.string("wikidata").length(32).nullable();
            table.string("wikipedia").nullable();

            table.unique(["osm_type", "osm_id"]);
        })
        .await
}
