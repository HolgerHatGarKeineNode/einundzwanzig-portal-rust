use laravel::config::queue::{DatabaseBatches, DatabaseFailedJobs, DatabaseQueue, Queue};
use laravel::config::{self, Env};

/// The PHP app owns `jobs` (integer timestamps) and `failed_jobs` in the shared database, so the
/// framework's queue tables, the batch tables included, carry a `queue_` prefix (queues.md, "The
/// jobs table").
#[config::section]
fn queue(env: &Env) -> Queue {
    let mut queue = Queue::from_env(env);

    queue.add_connection("database", DatabaseQueue::from_env(env).table("queue_jobs"));
    queue.failed = DatabaseFailedJobs::from_env(env).table("queue_failed_jobs").into();
    queue.batches = DatabaseBatches::new()
        .table("queue_job_batches")
        .jobs_table("queue_job_batch_jobs");

    queue
}
