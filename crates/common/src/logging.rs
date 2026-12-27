//! Shared `tracing-subscriber` setup.

use tracing_subscriber::EnvFilter;

/// Initializes the global tracing subscriber with an env-filter.
///
/// `RUST_LOG` drives the filter when set and valid. Otherwise the subscriber
/// falls back to `fallback_filter` — the same pattern the api has always used,
/// e.g. `"api=trace,tower_http=trace"`.
pub fn init_tracing(fallback_filter: &str) {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .or_else(|_| EnvFilter::try_new(fallback_filter))
                .expect("fallback tracing filter must be valid"),
        )
        .init();
}
