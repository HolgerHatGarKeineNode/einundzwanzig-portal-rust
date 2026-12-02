use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("personal_access_tokens", |table| {
            table.id();
            table.string("tokenable_type");
            table.big_integer("tokenable_id");
            table.string("name");
            table.string("token").length(64).unique();
            table.text("abilities").nullable();
            table.timestamp("last_used_at").precision(0).nullable();
            table.timestamp("expires_at").precision(0).nullable();
            table.timestamps().precision(0);

            table.index(["tokenable_type", "tokenable_id"]);
        })
        .await
}
