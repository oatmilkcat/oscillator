use std::ops::Deref;

use chrono::Utc;
use const_format::formatcp;

use db::Connection;

use super::models::{InsertJobModel, JobId, JobModel};
use crate::DbResult;

const JOB_SELECTS: &str = r#"
    id,
    kind,
    ref_id,
    payload,
    status,
    attempts,
    max_attempts,
    priority,
    run_after,
    locked_by,
    locked_at,
    last_error,
    created_at,
    updated_at
"#;

/// Base delay, in seconds, used to compute the exponential backoff applied to a
/// job that failed but still has attempts remaining. The delay for a given job is
/// `FAIL_BACKOFF_BASE_SECS * 2^(attempts - 1)`.
const FAIL_BACKOFF_BASE_SECS: i64 = 30;

/// How long a `running` job may hold its lease before it is considered stale and
/// swept back to `pending` by the next `claim`.
const STALE_LEASE_INTERVAL: &str = "5 minutes";

#[derive(Debug, Clone)]
pub struct JobRepo<'a> {
    conn: &'a Connection,
}

impl<'a> JobRepo<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub async fn get_by_id(&self, id: &JobId) -> DbResult<Option<JobModel>> {
        const QUERY: &str = formatcp!(
            r#"
                SELECT {JOB_SELECTS}
                FROM jobs
                WHERE jobs.id = $1
            "#
        );

        let job = sqlx::query_as::<_, JobModel>(QUERY)
            .bind(id)
            .fetch_optional(self.conn.deref())
            .await?;

        Ok(job)
    }

    /// Inserts a new job, enforcing dedup on `(kind, ref_id)` among jobs that are
    /// still `pending`/`running`.
    ///
    /// Returns the freshly created job, or `None` when an active job with the same
    /// `(kind, ref_id)` already exists (the insert was a no-op). Re-enqueuing a
    /// `completed`/`failed` ref is *not* a conflict, so a new row is created and the
    /// previous row is preserved for history.
    pub async fn enqueue(&self, job: InsertJobModel) -> DbResult<Option<JobModel>> {
        const QUERY: &str = formatcp!(
            r#"
                INSERT INTO jobs
                    (id, kind, ref_id, payload, status, attempts, max_attempts, priority,
                     run_after, locked_by, locked_at, last_error, created_at, updated_at)
                VALUES
                    ($1, $2, $3, $4, 'pending', 0, $5, $6,
                     COALESCE($7, NOW()), NULL, NULL, NULL, NOW(), NOW())
                ON CONFLICT DO NOTHING
                RETURNING {JOB_SELECTS}
            "#
        );

        let id = cuid2::create_id();

        let created = sqlx::query_as::<_, JobModel>(QUERY)
            .bind(&id)
            .bind(&job.kind)
            .bind(&job.ref_id)
            .bind(&job.payload)
            .bind(job.max_attempts)
            .bind(job.priority)
            .bind(job.run_after)
            .fetch_optional(self.conn.deref())
            .await?;

        Ok(created)
    }

    /// Claims up to `batch` due jobs for `worker_id`.
    ///
    /// Runs in a transaction: first stale `running` leases (locked more than
    /// [`STALE_LEASE_INTERVAL`] ago) are swept back to `pending`, then due `pending`
    /// jobs are selected `FOR UPDATE SKIP LOCKED` (so concurrent workers never see the
    /// same row) ordered by `priority DESC, created_at`, and finally marked `running`.
    /// Each claim increments `attempts`.
    pub async fn claim(&self, batch: i64, worker_id: &str) -> DbResult<Vec<JobModel>> {
        self.claim_inner(None, batch, worker_id).await
    }

    /// Like [`claim`](Self::claim), but restricted to jobs of a single `kind`.
    ///
    /// The workers runtime claims per kind so each stage can be limited by its own
    /// concurrency budget without ever holding a lease it cannot dispatch yet.
    pub async fn claim_kind(
        &self,
        kind: &str,
        batch: i64,
        worker_id: &str,
    ) -> DbResult<Vec<JobModel>> {
        self.claim_inner(Some(kind), batch, worker_id).await
    }

    async fn claim_inner(
        &self,
        kind: Option<&str>,
        batch: i64,
        worker_id: &str,
    ) -> DbResult<Vec<JobModel>> {
        let mut tx = self.conn.begin().await?;

        const SWEEP_QUERY: &str = formatcp!(
            r#"
                UPDATE jobs
                SET status = 'pending',
                    locked_by = NULL,
                    locked_at = NULL,
                    updated_at = NOW()
                WHERE status = 'running'
                  AND locked_at < NOW() - INTERVAL '{STALE_LEASE_INTERVAL}'
            "#
        );

        sqlx::query(SWEEP_QUERY).execute(&mut *tx).await?;

        let ids: Vec<JobId> = match kind {
            Some(kind) => {
                const SELECT_KIND_QUERY: &str = r#"
                    SELECT id
                    FROM jobs
                    WHERE status = 'pending'
                      AND kind = $2
                      AND run_after <= NOW()
                    ORDER BY priority DESC, created_at
                    LIMIT $1
                    FOR UPDATE SKIP LOCKED
                "#;

                sqlx::query_scalar(SELECT_KIND_QUERY)
                    .bind(batch)
                    .bind(kind)
                    .fetch_all(&mut *tx)
                    .await?
            }
            None => {
                const SELECT_QUERY: &str = r#"
                    SELECT id
                    FROM jobs
                    WHERE status = 'pending'
                      AND run_after <= NOW()
                    ORDER BY priority DESC, created_at
                    LIMIT $1
                    FOR UPDATE SKIP LOCKED
                "#;

                sqlx::query_scalar(SELECT_QUERY)
                    .bind(batch)
                    .fetch_all(&mut *tx)
                    .await?
            }
        };

        if ids.is_empty() {
            tx.commit().await?;
            return Ok(Vec::new());
        }

        const CLAIM_QUERY: &str = formatcp!(
            r#"
                UPDATE jobs
                SET status = 'running',
                    attempts = attempts + 1,
                    locked_by = $1,
                    locked_at = NOW(),
                    updated_at = NOW()
                WHERE jobs.id = ANY($2)
                RETURNING {JOB_SELECTS}
            "#
        );

        let jobs = sqlx::query_as::<_, JobModel>(CLAIM_QUERY)
            .bind(worker_id)
            .bind(&ids)
            .fetch_all(&mut *tx)
            .await?;

        tx.commit().await?;

        Ok(jobs)
    }

    /// Marks a job `completed`, releasing its lease.
    pub async fn complete(&self, job_id: &JobId) -> DbResult<Option<JobModel>> {
        const QUERY: &str = formatcp!(
            r#"
                UPDATE jobs
                SET status = 'completed',
                    locked_by = NULL,
                    locked_at = NULL,
                    last_error = NULL,
                    updated_at = NOW()
                WHERE jobs.id = $1
                RETURNING {JOB_SELECTS}
            "#
        );

        let job = sqlx::query_as::<_, JobModel>(QUERY)
            .bind(job_id)
            .fetch_optional(self.conn.deref())
            .await?;

        Ok(job)
    }

    /// Records a failure for a job.
    ///
    /// While `attempts < max_attempts` the job returns to `pending` with an
    /// exponentially increasing `run_after` (see [`FAIL_BACKOFF_BASE_SECS`]); once the
    /// attempt budget is exhausted it becomes terminally `failed` (dead-letter).
    pub async fn fail(&self, job_id: &JobId, error: &str) -> DbResult<Option<JobModel>> {
        let current = match self.get_by_id(job_id).await? {
            Some(job) => job,
            None => return Ok(None),
        };

        let will_retry = current.attempts < current.max_attempts;
        let run_after = if will_retry {
            let exponent = current.attempts.saturating_sub(1).clamp(0, 30) as u32;
            let backoff_secs = FAIL_BACKOFF_BASE_SECS.saturating_mul(1i64 << exponent);
            Some(Utc::now() + chrono::Duration::seconds(backoff_secs))
        } else {
            None
        };

        const QUERY: &str = formatcp!(
            r#"
                UPDATE jobs
                SET status = CASE WHEN $2 THEN 'pending' ELSE 'failed' END,
                    run_after = COALESCE($3, run_after),
                    locked_by = NULL,
                    locked_at = NULL,
                    last_error = $4,
                    updated_at = NOW()
                WHERE jobs.id = $1
                RETURNING {JOB_SELECTS}
            "#
        );

        let updated = sqlx::query_as::<_, JobModel>(QUERY)
            .bind(job_id)
            .bind(will_retry)
            .bind(run_after)
            .bind(error)
            .fetch_optional(self.conn.deref())
            .await?;

        Ok(updated)
    }

    /// Re-enqueues a `failed` (dead-lettered) job by resetting it to `pending` with a
    /// fresh attempt budget. Returns `None` if no `failed` job with that id exists.
    pub async fn retry(&self, job_id: &JobId) -> DbResult<Option<JobModel>> {
        const QUERY: &str = formatcp!(
            r#"
                UPDATE jobs
                SET status = 'pending',
                    attempts = 0,
                    run_after = NOW(),
                    locked_by = NULL,
                    locked_at = NULL,
                    last_error = NULL,
                    updated_at = NOW()
                WHERE jobs.id = $1
                  AND jobs.status = 'failed'
                RETURNING {JOB_SELECTS}
            "#
        );

        let job = sqlx::query_as::<_, JobModel>(QUERY)
            .bind(job_id)
            .fetch_optional(self.conn.deref())
            .await?;

        Ok(job)
    }
}

#[cfg(test)]
mod tests {
    use tokio::sync::Mutex;

    use super::*;
    use db::connection::get_connection;

    /// `claim` has global effects on the shared `jobs` table, so the integration
    /// tests are serialized to keep them from interfering with one another.
    static TEST_LOCK: Mutex<()> = Mutex::const_new(());

    async fn setup() -> Connection {
        let conn = get_connection(&std::env::var("POSTGRES_URL").unwrap_or_default()).await;
        sqlx::query("DELETE FROM jobs")
            .execute(conn.deref())
            .await
            .unwrap();
        conn
    }

    #[tokio::test]
    async fn test_enqueue_dedup() {
        let _guard = TEST_LOCK.lock().await;
        let conn = setup().await;
        let repo = JobRepo::new(&conn);

        let kind = "test-dedup";
        let ref_id = cuid2::create_id();

        let first = repo
            .enqueue(InsertJobModel {
                kind: kind.to_string(),
                ref_id: ref_id.clone(),
                payload: serde_json::json!({ "foo": "bar" }),
                priority: 0,
                max_attempts: 3,
                run_after: None,
            })
            .await
            .unwrap();
        assert!(first.is_some(), "the first enqueue should create a job");
        assert_eq!(first.as_ref().unwrap().status, "pending");

        let second = repo
            .enqueue(InsertJobModel {
                kind: kind.to_string(),
                ref_id,
                payload: serde_json::json!({ "foo": "baz" }),
                priority: 0,
                max_attempts: 3,
                run_after: None,
            })
            .await
            .unwrap();
        assert!(
            second.is_none(),
            "re-enqueuing an active (kind, ref_id) should be deduped"
        );
    }

    #[tokio::test]
    async fn test_concurrent_claims_disjoint() {
        let _guard = TEST_LOCK.lock().await;
        let conn = setup().await;

        let mut enqueued = Vec::new();
        {
            let repo = JobRepo::new(&conn);
            for i in 0..6 {
                let job = repo
                    .enqueue(InsertJobModel {
                        kind: "test-concurrent".to_string(),
                        ref_id: cuid2::create_id(),
                        payload: serde_json::json!({ "i": i }),
                        priority: 0,
                        max_attempts: 3,
                        run_after: None,
                    })
                    .await
                    .unwrap()
                    .unwrap();
                enqueued.push(job.id);
            }
        }
        assert_eq!(enqueued.len(), 6);

        let repo_a = JobRepo::new(&conn);
        let repo_b = JobRepo::new(&conn);
        let (claims_a, claims_b) =
            tokio::join!(repo_a.claim(4, "worker-1"), repo_b.claim(4, "worker-2"));
        let claims_a = claims_a.unwrap();
        let claims_b = claims_b.unwrap();

        let ids_b: std::collections::HashSet<String> =
            claims_b.iter().map(|j| j.id.clone()).collect();
        for job in &claims_a {
            assert!(
                !ids_b.contains(&job.id),
                "concurrent claims must not hand the same job to two workers"
            );
        }
        assert_eq!(
            claims_a.len() + claims_b.len(),
            enqueued.len(),
            "every job should be claimed exactly once"
        );
    }

    #[tokio::test]
    async fn test_claim_kind_only_claims_that_kind() {
        let _guard = TEST_LOCK.lock().await;
        let conn = setup().await;
        let repo = JobRepo::new(&conn);

        for kind in ["alpha", "beta"] {
            for _ in 0..2 {
                repo.enqueue(InsertJobModel {
                    kind: kind.to_string(),
                    ref_id: cuid2::create_id(),
                    payload: serde_json::json!({}),
                    priority: 0,
                    max_attempts: 3,
                    run_after: None,
                })
                .await
                .unwrap()
                .unwrap();
            }
        }

        let alpha = repo.claim_kind("alpha", 10, "worker-1").await.unwrap();
        assert_eq!(alpha.len(), 2);
        assert!(alpha.iter().all(|job| job.kind == "alpha"));
        assert!(alpha.iter().all(|job| job.status == "running"));

        // The beta jobs are untouched and still claimable.
        let beta = repo.claim_kind("beta", 10, "worker-1").await.unwrap();
        assert_eq!(beta.len(), 2);
        assert!(beta.iter().all(|job| job.kind == "beta"));

        // Both kinds are now exhausted.
        assert!(repo
            .claim_kind("alpha", 10, "worker-1")
            .await
            .unwrap()
            .is_empty());
        assert!(repo
            .claim_kind("beta", 10, "worker-1")
            .await
            .unwrap()
            .is_empty());
    }

    #[tokio::test]
    async fn test_backoff_schedule() {
        let _guard = TEST_LOCK.lock().await;
        let conn = setup().await;
        let repo = JobRepo::new(&conn);

        let job = repo
            .enqueue(InsertJobModel {
                kind: "test-backoff".to_string(),
                ref_id: cuid2::create_id(),
                payload: serde_json::json!({}),
                priority: 0,
                max_attempts: 10,
                run_after: None,
            })
            .await
            .unwrap()
            .unwrap();

        // First failure: attempts == 1, so the job returns to pending with a base backoff.
        let claimed = repo.claim(1, "worker-1").await.unwrap();
        assert_eq!(claimed.len(), 1);
        assert_eq!(claimed[0].attempts, 1);

        let before1 = Utc::now();
        let retried1 = repo.fail(&job.id, "boom-1").await.unwrap().unwrap();
        assert_eq!(retried1.status, "pending");
        let delay1 = retried1.run_after - before1;
        assert!(
            retried1.run_after > before1,
            "run_after should be pushed into the future"
        );

        // Make the job immediately claimable again.
        sqlx::query("UPDATE jobs SET run_after = NOW() WHERE id = $1")
            .bind(&job.id)
            .execute(conn.deref())
            .await
            .unwrap();

        // Second failure: attempts == 2, so the backoff should be larger.
        let claimed = repo.claim(1, "worker-1").await.unwrap();
        assert_eq!(claimed[0].attempts, 2);

        let before2 = Utc::now();
        let retried2 = repo.fail(&job.id, "boom-2").await.unwrap().unwrap();
        assert_eq!(retried2.status, "pending");
        let delay2 = retried2.run_after - before2;

        assert!(
            delay2 > delay1,
            "the backoff should grow exponentially with the attempt count"
        );
    }

    #[tokio::test]
    async fn test_dead_letter() {
        let _guard = TEST_LOCK.lock().await;
        let conn = setup().await;
        let repo = JobRepo::new(&conn);

        let job = repo
            .enqueue(InsertJobModel {
                kind: "test-dead-letter".to_string(),
                ref_id: cuid2::create_id(),
                payload: serde_json::json!({}),
                priority: 0,
                max_attempts: 1,
                run_after: None,
            })
            .await
            .unwrap()
            .unwrap();

        let claimed = repo.claim(1, "worker-1").await.unwrap();
        assert_eq!(claimed[0].attempts, 1);

        // attempts (1) is no longer < max_attempts (1), so this failure is terminal.
        let failed = repo.fail(&job.id, "fatal").await.unwrap().unwrap();
        assert_eq!(failed.status, "failed");
        assert_eq!(failed.last_error.as_deref(), Some("fatal"));
    }

    #[tokio::test]
    async fn test_retry() {
        let _guard = TEST_LOCK.lock().await;
        let conn = setup().await;
        let repo = JobRepo::new(&conn);

        let job = repo
            .enqueue(InsertJobModel {
                kind: "test-retry".to_string(),
                ref_id: cuid2::create_id(),
                payload: serde_json::json!({}),
                priority: 0,
                max_attempts: 1,
                run_after: None,
            })
            .await
            .unwrap()
            .unwrap();

        repo.claim(1, "worker-1").await.unwrap();
        let failed = repo.fail(&job.id, "boom").await.unwrap().unwrap();
        assert_eq!(failed.status, "failed");

        let retried = repo.retry(&job.id).await.unwrap().unwrap();
        assert_eq!(retried.status, "pending");
        assert_eq!(retried.attempts, 0);
    }

    #[tokio::test]
    async fn test_complete() {
        let _guard = TEST_LOCK.lock().await;
        let conn = setup().await;
        let repo = JobRepo::new(&conn);

        let job = repo
            .enqueue(InsertJobModel {
                kind: "test-complete".to_string(),
                ref_id: cuid2::create_id(),
                payload: serde_json::json!({}),
                priority: 0,
                max_attempts: 3,
                run_after: None,
            })
            .await
            .unwrap()
            .unwrap();

        let claimed = repo.claim(1, "worker-1").await.unwrap();
        assert_eq!(claimed[0].attempts, 1);

        let completed = repo.complete(&job.id).await.unwrap().unwrap();
        assert_eq!(completed.status, "completed");
        assert!(completed.locked_by.is_none(), "lease should be released");
    }
}