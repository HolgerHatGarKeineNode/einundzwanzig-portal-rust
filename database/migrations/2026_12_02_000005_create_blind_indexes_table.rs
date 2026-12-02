use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("blind_indexes", |table| {
            table.string("indexable_type");
            table.big_integer("indexable_id");
            table.string("name");
            table.string("value");

            table.index(["indexable_type", "indexable_id"]);
            table.unique(["indexable_type", "indexable_id", "name"]);
            table.index(["name", "value"]);
        })
        .await
}
