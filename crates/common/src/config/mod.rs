//! Environment-based configuration shared by `api` and `workers`.
//!
//! [`Config::from_env`] reads the process environment; [`Config::from_lookup`]
//! parses an arbitrary key/value source so tests can exercise valid and
//! invalid environments without touching process-global state.

use std::path::PathBuf;

use crate::error::ConfigError;

/// Per-stage worker concurrency used when the corresponding
/// `WORKER_<STAGE>_CONCURRENCY` variable is unset.
const DEFAULT_WORKER_CONCURRENCY: usize = 4;

/// Default `MATCH_AUTO_APPLY_THRESHOLD`: a single, conflict-free candidate at
/// or above this score is applied automatically.
const DEFAULT_MATCH_AUTO_APPLY_THRESHOLD: f64 = 0.9;

/// Default `MATCH_REVIEW_THRESHOLD`: candidates below this score are dropped;
/// those between this and the auto-apply threshold go to the review queue.
const DEFAULT_MATCH_REVIEW_THRESHOLD: f64 = 0.5;

const DEFAULT_MUSICBRAINZ_URL: &str = "https://musicbrainz.org";
const DEFAULT_COVER_ART_ARCHIVE_URL: &str = "https://coverartarchive.org";

/// Fully resolved application configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    /// Postgres connection string (`DATABASE_URL`, required).
    pub database_url: String,
    /// Secret used to sign and verify JWTs (`JWT_SECRET`, required).
    pub jwt_secret: String,
    /// Root of the local media library (`LIBRARY_DIR`, required).
    pub library_dir: PathBuf,
    /// Per-stage worker concurrency limits.
    pub workers: WorkerConcurrency,
    /// S3-compatible object storage settings.
    pub s3: S3Config,
    /// External metadata provider endpoints.
    pub providers: ProviderConfig,
    /// Match scoring thresholds.
    pub matching: MatchingConfig,
    /// Keep cataloged tracks on local disk after a successful upload
    /// (`KEEP_LOCAL_AFTER_UPLOAD`, default `false`).
    pub keep_local_after_upload: bool,
}

impl Config {
    /// Loads the configuration from the process environment.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    /// Builds the configuration from an arbitrary environment source.
    ///
    /// [`Config::from_env`] delegates here; tests use this directly to feed
    /// synthetic environments.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        Ok(Self {
            database_url: require(&lookup, "DATABASE_URL")?,
            jwt_secret: require(&lookup, "JWT_SECRET")?,
            library_dir: PathBuf::from(require(&lookup, "LIBRARY_DIR")?),
            workers: WorkerConcurrency::from_lookup(&lookup)?,
            s3: S3Config::from_lookup(&lookup)?,
            providers: ProviderConfig::from_lookup(&lookup)?,
            matching: MatchingConfig::from_lookup(&lookup)?,
            keep_local_after_upload: parse_bool(&lookup, "KEEP_LOCAL_AFTER_UPLOAD", false)?,
        })
    }
}

/// Loads just the database URL from the environment.
///
/// For tools that only need database access — like the ops CLI — which should
/// not require the full application configuration.
pub fn database_url() -> Result<String, ConfigError> {
    let lookup = |key: &str| std::env::var(key).ok();
    require(&lookup, "DATABASE_URL")
}

/// Concurrency limits for the pipeline stages, one per job kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkerConcurrency {
    pub dir_scan: usize,
    pub scan_track: usize,
    pub catalog_track: usize,
    pub upload_track: usize,
    pub fetch_metadata: usize,
    pub fetch_art: usize,
    pub download_track: usize,
}

impl WorkerConcurrency {
    fn from_lookup(lookup: &impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        Ok(Self {
            dir_scan: parse_concurrency(
                lookup,
                "WORKER_DIR_SCAN_CONCURRENCY",
                DEFAULT_WORKER_CONCURRENCY,
            )?,
            scan_track: parse_concurrency(
                lookup,
                "WORKER_SCAN_TRACK_CONCURRENCY",
                DEFAULT_WORKER_CONCURRENCY,
            )?,
            catalog_track: parse_concurrency(
                lookup,
                "WORKER_CATALOG_TRACK_CONCURRENCY",
                DEFAULT_WORKER_CONCURRENCY,
            )?,
            upload_track: parse_concurrency(
                lookup,
                "WORKER_UPLOAD_TRACK_CONCURRENCY",
                DEFAULT_WORKER_CONCURRENCY,
            )?,
            fetch_metadata: parse_concurrency(
                lookup,
                "WORKER_FETCH_METADATA_CONCURRENCY",
                DEFAULT_WORKER_CONCURRENCY,
            )?,
            fetch_art: parse_concurrency(
                lookup,
                "WORKER_FETCH_ART_CONCURRENCY",
                DEFAULT_WORKER_CONCURRENCY,
            )?,
            download_track: parse_concurrency(
                lookup,
                "WORKER_DOWNLOAD_TRACK_CONCURRENCY",
                DEFAULT_WORKER_CONCURRENCY,
            )?,
        })
    }
}

/// S3-compatible object storage settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S3Config {
    /// Endpoint URL (`S3_ENDPOINT`, required).
    pub endpoint: String,
    /// Region name (`S3_REGION`, required).
    pub region: String,
    /// Bucket name (`S3_BUCKET`, required).
    pub bucket: String,
    /// Key prefix for uploaded objects (`S3_PREFIX`, default empty).
    pub prefix: String,
}

impl S3Config {
    fn from_lookup(lookup: &impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        Ok(Self {
            endpoint: require(lookup, "S3_ENDPOINT")?,
            region: require(lookup, "S3_REGION")?,
            bucket: require(lookup, "S3_BUCKET")?,
            prefix: optional(lookup, "S3_PREFIX").unwrap_or_default(),
        })
    }
}

/// Base URLs of the external metadata providers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderConfig {
    /// MusicBrainz service root (`MUSICBRAINZ_URL`).
    pub musicbrainz_url: String,
    /// Cover Art Archive service root (`COVER_ART_ARCHIVE_URL`).
    pub cover_art_archive_url: String,
}

impl ProviderConfig {
    fn from_lookup(lookup: &impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        Ok(Self {
            musicbrainz_url: optional(lookup, "MUSICBRAINZ_URL")
                .unwrap_or_else(|| DEFAULT_MUSICBRAINZ_URL.to_owned()),
            cover_art_archive_url: optional(lookup, "COVER_ART_ARCHIVE_URL")
                .unwrap_or_else(|| DEFAULT_COVER_ART_ARCHIVE_URL.to_owned()),
        })
    }
}

/// Thresholds governing the match scoring / auto-apply policy.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MatchingConfig {
    /// Scores at or above this (with a single candidate and no hint
    /// conflicts) are applied automatically (`MATCH_AUTO_APPLY_THRESHOLD`).
    pub auto_apply_threshold: f64,
    /// Minimum score for a candidate to reach the review queue
    /// (`MATCH_REVIEW_THRESHOLD`); lower-scoring candidates are dropped.
    pub review_threshold: f64,
}

impl MatchingConfig {
    fn from_lookup(lookup: &impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        Ok(Self {
            auto_apply_threshold: parse_threshold(
                lookup,
                "MATCH_AUTO_APPLY_THRESHOLD",
                DEFAULT_MATCH_AUTO_APPLY_THRESHOLD,
            )?,
            review_threshold: parse_threshold(
                lookup,
                "MATCH_REVIEW_THRESHOLD",
                DEFAULT_MATCH_REVIEW_THRESHOLD,
            )?,
        })
    }
}

/// Returns the trimmed, non-empty value for `key`, or [`ConfigError::Missing`].
fn require(
    lookup: &impl Fn(&str) -> Option<String>,
    key: &'static str,
) -> Result<String, ConfigError> {
    trimmed(lookup, key).ok_or(ConfigError::Missing(key))
}

/// Returns the trimmed, non-empty value for `key`, if present.
fn optional(lookup: &impl Fn(&str) -> Option<String>, key: &str) -> Option<String> {
    trimmed(lookup, key)
}

fn trimmed(lookup: &impl Fn(&str) -> Option<String>, key: &str) -> Option<String> {
    lookup(key)
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

/// Parses a per-stage concurrency variable; must be at least 1.
fn parse_concurrency(
    lookup: &impl Fn(&str) -> Option<String>,
    key: &'static str,
    default: usize,
) -> Result<usize, ConfigError> {
    match trimmed(lookup, key) {
        None => Ok(default),
        Some(value) => {
            let parsed: usize = value.parse().map_err(|_| ConfigError::Invalid {
                var: key,
                reason: format!("expected a positive integer, got {value:?}"),
            })?;
            if parsed == 0 {
                return Err(ConfigError::Invalid {
                    var: key,
                    reason: "must be at least 1".to_owned(),
                });
            }
            Ok(parsed)
        }
    }
}

/// Parses a threshold variable; values must lie in `[0.0, 1.0]`.
fn parse_threshold(
    lookup: &impl Fn(&str) -> Option<String>,
    key: &'static str,
    default: f64,
) -> Result<f64, ConfigError> {
    match trimmed(lookup, key) {
        None => Ok(default),
        Some(value) => {
            let parsed: f64 = value.parse().map_err(|_| ConfigError::Invalid {
                var: key,
                reason: format!("expected a number between 0.0 and 1.0, got {value:?}"),
            })?;
            if !(0.0..=1.0).contains(&parsed) {
                return Err(ConfigError::Invalid {
                    var: key,
                    reason: format!("must be between 0.0 and 1.0, got {value:?}"),
                });
            }
            Ok(parsed)
        }
    }
}

/// Parses a boolean variable (`true`/`false`, case-insensitive).
fn parse_bool(
    lookup: &impl Fn(&str) -> Option<String>,
    key: &'static str,
    default: bool,
) -> Result<bool, ConfigError> {
    match trimmed(lookup, key) {
        None => Ok(default),
        Some(value) => match value.to_ascii_lowercase().as_str() {
            "true" => Ok(true),
            "false" => Ok(false),
            _ => Err(ConfigError::Invalid {
                var: key,
                reason: format!("expected \"true\" or \"false\", got {value:?}"),
            }),
        },
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::path::PathBuf;

    use super::*;

    const REQUIRED_VARS: [&str; 6] = [
        "DATABASE_URL",
        "JWT_SECRET",
        "LIBRARY_DIR",
        "S3_ENDPOINT",
        "S3_REGION",
        "S3_BUCKET",
    ];

    fn valid_env() -> HashMap<&'static str, &'static str> {
        HashMap::from([
            (
                "DATABASE_URL",
                "postgres://oscillator:secret@localhost:5432/oscillator",
            ),
            ("JWT_SECRET", "dev-jwt-secret"),
            ("LIBRARY_DIR", "/srv/library"),
            ("S3_ENDPOINT", "http://localhost:9000"),
            ("S3_REGION", "us-east-1"),
            ("S3_BUCKET", "oscillator"),
        ])
    }

    fn config_from(env: &HashMap<&'static str, &'static str>) -> Result<Config, ConfigError> {
        Config::from_lookup(|key| env.get(key).map(|value| (*value).to_owned()))
    }

    #[test]
    fn parses_valid_env_with_defaults() {
        let config = config_from(&valid_env()).expect("valid env should parse");

        assert_eq!(
            config.database_url,
            "postgres://oscillator:secret@localhost:5432/oscillator"
        );
        assert_eq!(config.jwt_secret, "dev-jwt-secret");
        assert_eq!(config.library_dir, PathBuf::from("/srv/library"));

        assert_eq!(
            config.workers,
            WorkerConcurrency {
                dir_scan: DEFAULT_WORKER_CONCURRENCY,
                scan_track: DEFAULT_WORKER_CONCURRENCY,
                catalog_track: DEFAULT_WORKER_CONCURRENCY,
                upload_track: DEFAULT_WORKER_CONCURRENCY,
                fetch_metadata: DEFAULT_WORKER_CONCURRENCY,
                fetch_art: DEFAULT_WORKER_CONCURRENCY,
                download_track: DEFAULT_WORKER_CONCURRENCY,
            }
        );

        assert_eq!(
            config.s3,
            S3Config {
                endpoint: "http://localhost:9000".to_owned(),
                region: "us-east-1".to_owned(),
                bucket: "oscillator".to_owned(),
                prefix: String::new(),
            }
        );

        assert_eq!(
            config.providers,
            ProviderConfig {
                musicbrainz_url: DEFAULT_MUSICBRAINZ_URL.to_owned(),
                cover_art_archive_url: DEFAULT_COVER_ART_ARCHIVE_URL.to_owned(),
            }
        );

        assert_eq!(
            config.matching,
            MatchingConfig {
                auto_apply_threshold: DEFAULT_MATCH_AUTO_APPLY_THRESHOLD,
                review_threshold: DEFAULT_MATCH_REVIEW_THRESHOLD,
            }
        );

        assert!(!config.keep_local_after_upload);
    }

    #[test]
    fn parses_env_overrides_and_trims_values() {
        let mut env = valid_env();
        env.extend([
            ("LIBRARY_DIR", "  /srv/library  "),
            ("WORKER_UPLOAD_TRACK_CONCURRENCY", "8"),
            ("WORKER_FETCH_ART_CONCURRENCY", "1"),
            ("S3_PREFIX", "media/"),
            ("KEEP_LOCAL_AFTER_UPLOAD", "TRUE"),
            ("MATCH_AUTO_APPLY_THRESHOLD", "0.95"),
            ("MATCH_REVIEW_THRESHOLD", "0.4"),
            ("MUSICBRAINZ_URL", "https://musicbrainz.example.org"),
            ("COVER_ART_ARCHIVE_URL", "https://caa.example.org"),
        ]);

        let config = config_from(&env).expect("valid env should parse");

        assert_eq!(config.library_dir, PathBuf::from("/srv/library"));
        assert_eq!(config.workers.upload_track, 8);
        assert_eq!(config.workers.fetch_art, 1);
        assert_eq!(config.workers.dir_scan, DEFAULT_WORKER_CONCURRENCY);
        assert_eq!(config.s3.prefix, "media/");
        assert!(config.keep_local_after_upload);
        assert!((config.matching.auto_apply_threshold - 0.95).abs() < f64::EPSILON);
        assert!((config.matching.review_threshold - 0.4).abs() < f64::EPSILON);
        assert_eq!(
            config.providers.musicbrainz_url,
            "https://musicbrainz.example.org"
        );
        assert_eq!(
            config.providers.cover_art_archive_url,
            "https://caa.example.org"
        );
    }

    #[test]
    fn missing_required_vars_produce_clear_errors() {
        for var in REQUIRED_VARS {
            let mut env = valid_env();
            env.remove(var);

            let err = config_from(&env).expect_err("a missing required var should fail");
            assert!(
                matches!(err, ConfigError::Missing(missing) if missing == var),
                "expected Missing({var:?}), got {err:?}"
            );
            assert_eq!(
                err.to_string(),
                format!("missing required environment variable: {var}")
            );
        }

        // A blank value counts as missing.
        let mut env = valid_env();
        env.insert("DATABASE_URL", "   ");
        assert!(matches!(
            config_from(&env).unwrap_err(),
            ConfigError::Missing("DATABASE_URL")
        ));
    }

    #[test]
    fn invalid_values_produce_clear_errors() {
        let cases = [
            ("WORKER_SCAN_TRACK_CONCURRENCY", "many", "integer"),
            ("WORKER_SCAN_TRACK_CONCURRENCY", "-1", "integer"),
            ("WORKER_SCAN_TRACK_CONCURRENCY", "0", "at least 1"),
            ("MATCH_AUTO_APPLY_THRESHOLD", "1.5", "between 0.0 and 1.0"),
            ("MATCH_REVIEW_THRESHOLD", "nan", "between 0.0 and 1.0"),
            ("KEEP_LOCAL_AFTER_UPLOAD", "maybe", "\"true\" or \"false\""),
        ];

        for (var, value, expected_reason) in cases {
            let mut env = valid_env();
            env.insert(var, value);

            let err = config_from(&env).expect_err("an invalid value should fail");
            match err {
                ConfigError::Invalid {
                    var: err_var,
                    reason,
                } => {
                    assert_eq!(err_var, var);
                    assert!(
                        reason.contains(expected_reason),
                        "reason {reason:?} should mention {expected_reason:?}"
                    );
                }
                other => panic!("expected Invalid for {var}={value:?}, got {other:?}"),
            }
        }
    }
}
