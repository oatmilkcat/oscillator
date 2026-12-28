//! Worker runtime: per-kind claim loop, dispatch over bounded channels,
//! `LISTEN`-based wakeups with a polling fallback, and graceful shutdown.

use std::sync::Arc;
use std::time::Duration;

use common::config::{Config, WorkerConcurrency};
use db::Connection;
use domain::job::{models::JobModel, repository::JobRepo};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc};
use tokio::task::JoinHandle;

use crate::executor::{NOOP_KIND, ExecutorRegistry};

/// Polling fallback interval; covers dropped `LISTEN` notifications and
/// restarts.
const POLL_INTERVAL: Duration = Duration::from_secs(30);

/// Postgres channel job notifications are published on (see the
/// `jobs_notify_trigger` migration).
const LISTEN_CHANNEL: &str = "jobs";

/// Delay before reconnecting the `LISTEN` connection after a failure.
const LISTENER_RECONNECT_DELAY: Duration = Duration::from_secs(5);

/// Capacity of the wakeup channel between the listener task and the claim
/// loop; bursts of notifications coalesce into at most this many pending
/// wakeups.
const WAKEUP_CAPACITY: usize = 64;

/// Concurrency for the no-op validation kind, which is not a configured
/// pipeline stage.
const NOOP_CONCURRENCY: usize = 4;

/// A dispatched job paired with the permit guarding its execution. The permit
/// is released when the reader task finishes the job.
type DispatchedJob = (JobModel, OwnedSemaphorePermit);

/// A pipeline stage the runtime can dispatch: a job kind and its concurrency
/// budget.
struct Stage {
    kind: &'static str,
    concurrency: usize,
}

/// A stage with its live semaphore and dispatch channel.
struct ActiveStage {
    kind: &'static str,
    sem: Arc<Semaphore>,
    tx: mpsc::Sender<DispatchedJob>,
}

pub struct WorkerRuntime {
    conn: Arc<Connection>,
    database_url: String,
    registry: ExecutorRegistry,
    worker_id: String,
    stages: Vec<Stage>,
}

impl WorkerRuntime {
    pub fn new(
        conn: Arc<Connection>,
        database_url: String,
        registry: ExecutorRegistry,
        worker_id: String,
        config: &Config,
    ) -> Self {
        let stages = configured_stages(&registry, &config.workers);
        Self {
            conn,
            database_url,
            registry,
            worker_id,
            stages,
        }
    }

    /// Starts the reader tasks and the `LISTEN` forwarder, runs the claim loop
    /// until SIGTERM, then drains in-flight jobs and returns.
    pub async fn run(self) {
        let Self {
            conn,
            database_url,
            registry,
            worker_id,
            stages,
        } = self;

        // Wake the claim loop on enqueues (forwarded by the listener task) and
        // whenever a job finishes and frees a permit; the polling interval
        // below is the fallback for dropped notifications and restarts.
        let (wake_tx, mut wake_rx) = mpsc::channel::<()>(WAKEUP_CAPACITY);

        // One bounded channel + reader task per stage. Each dispatched job
        // carries a semaphore permit acquired at claim time, so the claim loop
        // never holds a lease it cannot dispatch yet, and a stage never runs
        // more than its configured concurrency.
        let mut readers: Vec<JoinHandle<()>> = Vec::new();
        let mut active: Vec<ActiveStage> = Vec::new();

        for stage in stages {
            let sem = Arc::new(Semaphore::new(stage.concurrency));
            let (tx, mut rx) = mpsc::channel::<DispatchedJob>(stage.concurrency);

            // The reader spawns an executor task per received job; the permit
            // rides along in the channel and is released when the job finishes.
            let conn = conn.clone();
            let registry = registry.clone();
            let wake_tx = wake_tx.clone();
            readers.push(tokio::spawn(async move {
                let mut executors = Vec::new();
                while let Some((job, permit)) = rx.recv().await {
                    let conn = conn.clone();
                    let registry = registry.clone();
                    let wake_tx = wake_tx.clone();
                    executors.push(tokio::spawn(async move {
                        run_job(&conn, &registry, job).await;
                        drop(permit);
                        // A permit just freed up; nudge the claim loop so the
                        // queue keeps draining without waiting for the poll
                        // tick. Dropping the nudge when the channel is full is
                        // safe: a queued wakeup will observe the freed permit.
                        let _ = wake_tx.try_send(());
                    }));
                }

                // Channel closed: wait for every executor this reader spawned.
                for executor in executors {
                    if let Err(err) = executor.await {
                        tracing::error!(%err, "executor task failed during drain");
                    }
                }
            }));

            active.push(ActiveStage {
                kind: stage.kind,
                sem,
                tx,
            });
        }

        spawn_jobs_listener(database_url, wake_tx);

        let mut sigterm =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                .expect("failed to register SIGTERM handler");
        let mut interval = tokio::time::interval(POLL_INTERVAL);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

        let repo = JobRepo::new(&conn);

        loop {
            tokio::select! {
                wakeup = wake_rx.recv() => {
                    if wakeup.is_none() {
                        tracing::warn!("jobs listener unavailable; relying on the polling fallback");
                        tokio::time::sleep(POLL_INTERVAL).await;
                    }
                }
                _ = interval.tick() => {}
                _ = sigterm.recv() => {
                    tracing::info!("SIGTERM received; stopping claims and draining in-flight jobs");
                    break;
                }
            }

            claim_cycle(&repo, &active, &worker_id).await;
        }

        // Drain: closing the kind channels lets readers finish queued and
        // in-flight jobs (releasing each lease via complete/fail), then exit.
        drop(active);
        for reader in readers {
            if let Err(err) = reader.await {
                tracing::error!(%err, "worker task failed during drain");
            }
        }

        tracing::info!("drained all in-flight jobs; exiting");
    }
}

/// Claims due jobs for every stage with free permits, then dispatches each
/// claimed job to its stage channel.
async fn claim_cycle(repo: &JobRepo<'_>, active: &[ActiveStage], worker_id: &str) {
    for stage in active {
        let free = stage.sem.available_permits();
        if free == 0 {
            continue;
        }

        let claimed = match repo.claim_kind(stage.kind, free as i64, worker_id).await {
            Ok(jobs) => jobs,
            Err(err) => {
                tracing::error!(%err, kind = stage.kind, "failed to claim jobs");
                continue;
            }
        };

        if claimed.is_empty() {
            continue;
        }
        tracing::debug!(kind = stage.kind, claimed = claimed.len(), "claimed jobs");

        for job in claimed {
            // The claim loop is the only permit acquirer, so a permit is
            // guaranteed to be available here.
            let permit = stage
                .sem
                .clone()
                .acquire_owned()
                .await
                .expect("stage semaphore closed");

            if let Err(err) = stage.tx.send((job, permit)).await {
                let (job, _permit) = err.0;
                tracing::warn!(
                    kind = stage.kind,
                    job_id = %job.id,
                    "could not dispatch job; its lease will expire and it will be retried"
                );
            }
        }
    }
}

/// Runs a job's executor, then completes or fails the job with full context.
async fn run_job(conn: &Connection, registry: &ExecutorRegistry, job: JobModel) {
    let repo = JobRepo::new(conn);

    let Some(executor) = registry.get(&job.kind) else {
        // Unreachable in practice: the claim loop only claims kinds with a
        // registered executor.
        tracing::error!(job_id = %job.id, kind = %job.kind, "no executor registered for claimed kind");
        let _ = repo.fail(&job.id, "no executor registered for job kind").await;
        return;
    };

    match executor(job.clone()).await {
        Ok(()) => match repo.complete(&job.id).await {
            Ok(_) => tracing::info!(
                job_id = %job.id,
                kind = %job.kind,
                attempts = job.attempts,
                "job completed"
            ),
            Err(err) => {
                tracing::error!(%err, job_id = %job.id, "failed to mark job completed")
            }
        },
        Err(err) => {
            tracing::error!(
                job_id = %job.id,
                kind = %job.kind,
                ref_id = %job.ref_id,
                attempts = job.attempts,
                max_attempts = job.max_attempts,
                error = %err,
                "job failed"
            );

            match repo.fail(&job.id, &err).await {
                Ok(Some(updated)) if updated.status == "failed" => tracing::error!(
                    job_id = %job.id,
                    kind = %job.kind,
                    last_error = %updated.last_error.unwrap_or_default(),
                    "job dead-lettered after exhausting attempts"
                ),
                Ok(Some(updated)) => tracing::info!(
                    job_id = %job.id,
                    kind = %job.kind,
                    run_after = %updated.run_after,
                    "job scheduled for retry"
                ),
                Ok(None) => {
                    tracing::error!(job_id = %job.id, "job vanished before its failure could be recorded")
                }
                Err(err) => {
                    tracing::error!(%err, job_id = %job.id, "failed to record job failure")
                }
            }
        }
    }
}

/// Keeps a dedicated `LISTEN` connection alive, forwarding notifications into
/// the claim loop's wakeup channel and reconnecting after failures.
fn spawn_jobs_listener(database_url: String, wakeups: mpsc::Sender<()>) {
    tokio::spawn(async move {
        loop {
            match sqlx::postgres::PgListener::connect(&database_url).await {
                Ok(mut listener) => {
                    if let Err(err) = listener.listen(LISTEN_CHANNEL).await {
                        tracing::error!(%err, channel = LISTEN_CHANNEL, "failed to subscribe to job notifications");
                    } else {
                        tracing::info!(channel = LISTEN_CHANNEL, "jobs listener subscribed");
                    }

                    loop {
                        match listener.recv().await {
                            Ok(notification) => {
                                tracing::debug!(
                                    payload = %notification.payload(),
                                    "job notification received"
                                );
                                if wakeups.send(()).await.is_err() {
                                    return; // the claim loop is gone
                                }
                            }
                            Err(err) => {
                                tracing::error!(%err, "jobs listener connection lost; reconnecting");
                                break;
                            }
                        }
                    }
                }
                Err(err) => {
                    tracing::error!(%err, "failed to connect jobs listener");
                }
            }

            tokio::time::sleep(LISTENER_RECONNECT_DELAY).await;
        }
    });
}

/// Builds the stage list from config, keeping only kinds that have a
/// registered executor. Jobs of other kinds stay `pending` until their
/// executor lands.
fn configured_stages(registry: &ExecutorRegistry, workers: &WorkerConcurrency) -> Vec<Stage> {
    let all = [
        Stage {
            kind: "dir_scan",
            concurrency: workers.dir_scan,
        },
        Stage {
            kind: "scan_track",
            concurrency: workers.scan_track,
        },
        Stage {
            kind: "catalog_track",
            concurrency: workers.catalog_track,
        },
        Stage {
            kind: "upload_track",
            concurrency: workers.upload_track,
        },
        Stage {
            kind: "fetch_metadata",
            concurrency: workers.fetch_metadata,
        },
        Stage {
            kind: "fetch_art",
            concurrency: workers.fetch_art,
        },
        Stage {
            kind: "download_track",
            concurrency: workers.download_track,
        },
        Stage {
            kind: NOOP_KIND,
            concurrency: NOOP_CONCURRENCY,
        },
    ];

    all.into_iter()
        .filter(|stage| registry.contains(stage.kind))
        .collect()
}
