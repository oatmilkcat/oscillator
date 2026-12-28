-- The original users migration used TIMESTAMP (without time zone) for
-- created_at/updated_at, but the models decode DateTime<Utc>, which requires
-- TIMESTAMPTZ. Convert the columns, treating existing values as UTC.
ALTER TABLE users ALTER COLUMN created_at TYPE TIMESTAMPTZ USING created_at AT TIME ZONE 'UTC';
ALTER TABLE users ALTER COLUMN updated_at TYPE TIMESTAMPTZ USING updated_at AT TIME ZONE 'UTC';
