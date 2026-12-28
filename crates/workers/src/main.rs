mod executor;
mod runtime;

use std::sync::Arc;

use common::{Config, logging};
use runtime::WorkerRuntime;

#[tokio::main]
async fn main() {
    logging::init_tracing("workers=trace");

    let config = match Config::from_env() {
        Ok(config) => config,
        Err(err) => {
            tracing::error!(%err, "failed to load configuration");
            std::process::exit(1);
        }
    };

    tracing::info!(
        library_dir = %config.library_dir.display(),
        bucket = %config.s3.bucket,
        "configuration loaded"
    );

    let conn = Arc::new(db::connection::get_connection(&config.database_url).await);

    let worker_id = format!("workers-{}", std::process::id());
    tracing::info!(%worker_id, "starting worker runtime");

    let runtime = WorkerRuntime::new(
        conn,
        config.database_url.clone(),
        executor::ExecutorRegistry::with_defaults(),
        worker_id,
        &config,
    );

    runtime.run().await;
}
