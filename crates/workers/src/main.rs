use common::{Config, logging};

fn main() {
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
        keep_local_after_upload = config.keep_local_after_upload,
        "configuration loaded"
    );

    // CAT-13 builds the claim loop, per-kind executors, and graceful shutdown
    // on top of this configuration.
}
