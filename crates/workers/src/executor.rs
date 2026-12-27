//! Executor registry: maps job kinds to executor functions.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use domain::job::models::JobModel;

/// Outcome of an executor run. `Ok(())` completes the job; `Err(message)`
/// fails it — the message is recorded as `last_error` and the job is retried
/// with backoff or dead-lettered.
pub type ExecutorResult = Result<(), String>;

/// A boxed future returned by an executor.
pub type BoxFuture = Pin<Box<dyn Future<Output = ExecutorResult> + Send>>;

/// A type-erased executor function.
pub type ExecutorFn = dyn Fn(JobModel) -> BoxFuture + Send + Sync;

/// The no-op kind, used to validate the end-to-end machinery.
pub const NOOP_KIND: &str = "noop";

/// Maps job kinds to executor functions. Cheap to clone (executors are
/// `Arc`s); the runtime clones it into reader tasks.
#[derive(Clone, Default)]
pub struct ExecutorRegistry {
    executors: HashMap<String, Arc<ExecutorFn>>,
}

impl ExecutorRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// The registry's default contents: the no-op kind. The real pipeline
    /// executors will be registered here as they land (CAT-17 scan/catalog,
    /// CAT-20 fetch_metadata, CAT-22 fetch_art, CAT-12/23 upload_track,
    /// CAT-24 download_track).
    pub fn with_defaults() -> Self {
        let mut registry = Self::new();
        registry.register(NOOP_KIND, noop_executor);
        registry
    }

    pub fn register(
        &mut self,
        kind: impl Into<String>,
        executor: impl Fn(JobModel) -> BoxFuture + Send + Sync + 'static,
    ) {
        self.executors.insert(kind.into(), Arc::new(executor));
    }

    pub fn contains(&self, kind: &str) -> bool {
        self.executors.contains_key(kind)
    }

    pub fn get(&self, kind: &str) -> Option<Arc<ExecutorFn>> {
        self.executors.get(kind).cloned()
    }
}

fn noop_executor(job: JobModel) -> BoxFuture {
    Box::pin(async move {
        tracing::debug!(job_id = %job.id, "noop executor");
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_tracks_registered_kinds() {
        let mut registry = ExecutorRegistry::new();
        assert!(!registry.contains(NOOP_KIND));
        assert!(registry.get(NOOP_KIND).is_none());

        registry.register(NOOP_KIND, noop_executor);

        assert!(registry.contains(NOOP_KIND));
        assert!(registry.get(NOOP_KIND).is_some());
        assert!(registry.get("scan_track").is_none());
    }

    #[test]
    fn default_registry_ships_the_noop_kind() {
        let registry = ExecutorRegistry::with_defaults();
        assert!(registry.contains(NOOP_KIND));
    }
}
