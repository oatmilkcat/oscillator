use std::ops::Deref;

use db::Connection;

use super::models::{InsertUserModel, UpdateUserModel, UserModel};
use crate::DbResult;

#[derive(Debug, Clone)]
pub struct UserRepo<'a> {
    conn: &'a Connection,
}

impl<'a> UserRepo<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub async fn get_all(&self) -> DbResult<Vec<UserModel>> {
        let users = sqlx::query_as::<_, UserModel>("SELECT * FROM users ORDER BY created_at DESC")
            .fetch_all(self.conn.deref())
            .await?;

        Ok(users)
    }

    pub async fn get_by_id(&self, id: &str) -> DbResult<Option<UserModel>> {
        let user = sqlx::query_as::<_, UserModel>("SELECT * FROM users WHERE id = $1")
            .bind(id)
            .fetch_optional(self.conn.deref())
            .await?;

        Ok(user)
    }

    pub async fn get_by_username(&self, username: &str) -> DbResult<Option<UserModel>> {
        let user = sqlx::query_as::<_, UserModel>("SELECT * FROM users WHERE username = $1")
            .bind(username)
            .fetch_optional(self.conn.deref())
            .await?;

        Ok(user)
    }

    pub async fn get_by_email(&self, email: &str) -> DbResult<Option<UserModel>> {
        let user = sqlx::query_as::<_, UserModel>("SELECT * FROM users WHERE email = $1")
            .bind(email)
            .fetch_optional(self.conn.deref())
            .await?;

        Ok(user)
    }

    pub async fn insert_one(
        &self,
        InsertUserModel {
            created_at,
            updated_at,
            display_name,
            username,
            email,
            password_hash,
            role,
        }: InsertUserModel,
    ) -> DbResult<UserModel> {
        let id = cuid2::create_id();

        let user = sqlx::query_as::<_, UserModel>(
            r#"
                INSERT INTO users
                    (id, created_at, updated_at, display_name, username, email, password_hash, role)
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
                RETURNING *
            "#,
        )
        .bind(&id)
        .bind(created_at)
        .bind(updated_at)
        .bind(&display_name)
        .bind(&username)
        .bind(&email)
        .bind(&password_hash)
        .bind(role)
        .fetch_one(self.conn.deref())
        .await?;

        Ok(user)
    }

    pub async fn update_one(
        &self,
        id: &str,
        UpdateUserModel {
            display_name,
            username,
            email,
            role,
        }: UpdateUserModel,
    ) -> DbResult<Option<UserModel>> {
        let maybe_user = sqlx::query_as::<_, UserModel>(
            r#"
                UPDATE users
                SET
                    updated_at = NOW(),
                    display_name = $2,
                    username = $3,
                    email = $4,
                    role = $5
                WHERE users.id = $1
                RETURNING *
            "#,
        )
        .bind(id)
        .bind(&display_name)
        .bind(&username)
        .bind(&email)
        .bind(role)
        .fetch_optional(self.conn.deref())
        .await?;

        Ok(maybe_user)
    }

    pub async fn delete_one(&self, id: &str) -> DbResult<u64> {
        let result = sqlx::query("DELETE FROM users WHERE id = $1")
            .bind(id)
            .execute(self.conn.deref())
            .await?;

        Ok(result.rows_affected())
    }
}
