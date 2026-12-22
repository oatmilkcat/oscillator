use chrono::{DateTime, Utc};
use sqlx::FromRow;

use crate::user::models::UserId;

pub type RefreshTokenId = String;

#[derive(Debug, FromRow)]
pub struct RefreshTokenModel {
    pub id: RefreshTokenId,
    pub user_id: UserId,
    pub token_hash: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug)]
pub struct InsertRefreshTokenModel {
    pub user_id: UserId,
    pub token_hash: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}
