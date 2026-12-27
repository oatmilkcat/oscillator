-- Wake workers immediately when jobs are enqueued. The workers' 30s polling
-- fallback covers dropped notifications and restarts.
CREATE FUNCTION notify_job_enqueued() RETURNS trigger AS $$
BEGIN
    PERFORM pg_notify('jobs', NEW.id);
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER jobs_notify_after_insert
    AFTER INSERT ON jobs
    FOR EACH ROW
    EXECUTE FUNCTION notify_job_enqueued();
