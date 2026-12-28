CREATE TABLE IF NOT EXISTS jobs (
    id TEXT PRIMARY KEY,
    kind TEXT NOT NULL,
    ref_id TEXT NOT NULL,
    payload JSONB NOT NULL DEFAULT '{}',
    status TEXT NOT NULL DEFAULT 'pending',
    attempts INT NOT NULL DEFAULT 0,
    max_attempts INT NOT NULL,
    priority INT NOT NULL DEFAULT 0,
    run_after TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    locked_by TEXT,
    locked_at TIMESTAMPTZ,
    last_error TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ,
    CONSTRAINT jobs_status_check CHECK (status IN ('pending', 'running', 'completed', 'failed'))
);

-- Dedup: at most one pending/running job per (kind, ref_id)
CREATE UNIQUE INDEX ix_jobs_kind_ref_active
    ON jobs (kind, ref_id)
    WHERE status IN ('pending', 'running');

-- Claim query: filter on status + run_after, order by priority then created_at
CREATE INDEX ix_jobs_claim
    ON jobs (status, run_after, priority DESC, created_at);