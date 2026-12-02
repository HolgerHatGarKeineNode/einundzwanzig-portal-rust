use laravel::db::{self, col};
use laravel::queue::{Queueable, job};
use laravel::testing::prelude::*;

#[derive(Queueable)]
struct Probe {
    value: i64,
}

#[job]
impl Probe {
    async fn handle(self) -> laravel::Result<()> {
        Ok(())
    }
}

fn app_with_the_database_queue() -> Application {
    app::testing::configure()
        .with_env("QUEUE_CONNECTION", "database")
        .create()
}

async fn column_type(table: &str, column: &str) -> laravel::Result<Option<String>> {
    db::table("information_schema.columns")
        .filter(col("table_name").eq(table) & col("column_name").eq(column))
        .value("data_type")
        .await
}

/// The framework's queue tables sit beside the PHP app's, which keep their integer timestamps.
#[laravel::test]
async fn the_queue_tables_do_not_replace_the_php_ones(_app: Application) -> laravel::Result<()> {
    for table in [
        "queue_jobs",
        "queue_failed_jobs",
        "queue_job_batches",
        "queue_job_batch_jobs",
    ] {
        assert!(
            column_type(table, "job_id").await?.is_some() || column_type(table, "id").await?.is_some(),
            "{table} is missing"
        );
    }

    assert_eq!(column_type("jobs", "created_at").await?.as_deref(), Some("integer"));
    assert_eq!(
        column_type("failed_jobs", "failed_at").await?.as_deref(),
        Some("timestamp without time zone")
    );
    assert_eq!(
        column_type("queue_jobs", "created_at").await?.as_deref(),
        Some("timestamp without time zone")
    );

    Ok(())
}

#[laravel::test(app = app_with_the_database_queue)]
async fn a_queued_job_goes_to_the_prefixed_table(_app: Application) -> laravel::Result<()> {
    Probe { value: 1 }.dispatch().await?;

    assert_eq!(db::table("queue_jobs").count().await?, 1);
    assert_eq!(db::table("jobs").count().await?, 0);

    Ok(())
}
