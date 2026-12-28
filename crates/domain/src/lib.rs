use thiserror::Error;

pub mod album;
pub mod artist;
pub mod auth;
pub mod job;
pub mod refresh_token;
pub mod track;
pub mod user;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("sql error: {0}")]
    SqlError(#[from] sqlx::Error),

    #[error("password hash error: {0}")]
    PasswordHashError(String),
}

pub type DbResult<T> = Result<T, DbError>;
