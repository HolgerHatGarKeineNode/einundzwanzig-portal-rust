use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("oauth_clients", |table| {
            table.uuid("id").primary();
            table.string("owner_type").nullable();
            table.big_integer("owner_id").nullable();
            table.string("name");
            table.string("secret").nullable();
            table.string("provider").nullable();
            table.text("redirect_uris");
            table.text("grant_types");
            table.boolean("revoked");
            table.timestamps().precision(0);

            table.index(["owner_type", "owner_id"]);
        })
        .await?;

    tx.schema()
        .create("oauth_access_tokens", |table| {
            table.char("id").length(80).primary();
            table.big_integer("user_id").nullable().index();
            table.uuid("client_id");
            table.string("name").nullable();
            table.text("scopes").nullable();
            table.boolean("revoked");
            table.timestamps().precision(0);
            table.timestamp("expires_at").precision(0).nullable();
        })
        .await
}
