use laravel::db::AnyTransaction;

// The PHP app owns `jobs` (integer timestamps) and `failed_jobs` in the shared database, so the
// framework's queue tables, the batch tables included, carry a `queue_` prefix (src/config/queue.rs).
//
// Both apps record migrations in the same `migrations` table (id, migration, batch). Each runs
// only its own files that have no row yet and ignores the other's rows, so this migration gets
// the next batch number. A later `php artisan migrate:rollback` of that batch only reports
// "Migration not found" for it. Sessions and cache live in Redis and need no tables.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("queue_jobs", |table| {
            table.id();
            table.string("queue").index();
            table.long_text("payload");
            table.integer("attempts").default(0);
            table.timestamp("reserved_at").nullable();
            table.timestamp("available_at");
            table.timestamp("created_at");
        })
        .await?;

    tx.schema()
        .create("queue_failed_jobs", |table| {
            table.id();
            table.string("job_id").length(36).unique();
            table.string("connection");
            table.string("queue");
            table.long_text("payload");
            table.long_text("error");
            table.timestamp("failed_at");

            table.index(["connection", "queue", "failed_at"]);
        })
        .await?;

    tx.schema()
        .create("queue_job_batches", |table| {
            table.string("id").length(36).primary();
            table.string("name").nullable();
            table.integer("total_jobs");
            table.integer("pending_jobs");
            table.integer("failed_jobs");
            table.long_text("options");
            table.timestamp("created_at");
            table.timestamp("cancelled_at").nullable();
            table.timestamp("finished_at").nullable();
        })
        .await?;

    tx.schema()
        .create("queue_job_batch_jobs", |table| {
            table.string("batch_id").length(36);
            table.string("job_id").length(36);
            table.string("status").length(16);

            table.primary(["batch_id", "job_id"]);
        })
        .await
}
