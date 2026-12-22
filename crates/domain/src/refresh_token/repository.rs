use std::ops::Deref;

use db::Connection;

use super::models::{InsertRefreshTokenModel, RefreshTokenId, RefreshTokenModel};
use crate::DbResult;

#[derive(Debug, Clone)]
pub struct RefreshTokenRepo<'a> {
    conn: &'a Connection,
}

impl<'a> RefreshTokenRepo<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub async fn get_by_hash(&self, token_hash: &str) -> DbResult<Option<RefreshTokenModel>> {
        let token = sqlx::query_as::<_, RefreshTokenModel>(
            "SELECT * FROM refresh_tokens WHERE token_hash = $1",
        )
        .bind(token_hash)
        .fetch_optional(self.conn.deref())
        .await?;

        Ok(token)
    }

    pub async fn insert_one(
        &self,
        InsertRefreshTokenModel {
            user_id,
            token_hash,
            created_at,
            expires_at,
        }: InsertRefreshTokenModel,
    ) -> DbResult<RefreshTokenModel> {
        let id = cuid2::create_id();

        let token = sqlx::query_as::<_, RefreshTokenModel>(
            r#"
                INSERT INTO refresh_tokens
                    (id, user_id, token_hash, created_at, expires_at)
                VALUES ($1, $2, $3, $4, $5)
                RETURNING *
            "#,
        )
        .bind(&id)
        .bind(user_id)
        .bind(token_hash)
        .bind(created_at)
        .bind(expires_at)
        .fetch_one(self.conn.deref())
        .await?;

        Ok(token)
    }

    pub async fn delete_one(&self, id: &RefreshTokenId) -> DbResult<u64> {
        let result = sqlx::query("DELETE FROM refresh_tokens WHERE id = $1")
            .bind(id)
            .execute(self.conn.deref())
            .await?;

        Ok(result.rows_affected())
    }
}
