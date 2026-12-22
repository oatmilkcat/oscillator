use std::time::Duration;

use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, TimeDelta, Utc};
use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};

use crate::{
    DbError, DbResult,
    refresh_token::{models::InsertRefreshTokenModel, repository::RefreshTokenRepo},
    user::{
        models::{InsertUserModel, UserId, UserModel, UserRole},
        repository::UserRepo,
    },
};

pub const REFRESH_TOKEN_LIFETIME: Duration = Duration::from_secs(60 * 60 * 24 * 30);

#[derive(Debug)]
pub struct NewUser {
    pub display_name: Option<String>,
    pub username: String,
    pub email: String,
    pub password: String,
    pub role: UserRole,
}

#[derive(Debug)]
pub struct AuthService<'a> {
    repo: UserRepo<'a>,
    tokens: RefreshTokenRepo<'a>,
}

impl<'a> AuthService<'a> {
    pub fn new(repo: UserRepo<'a>, tokens: RefreshTokenRepo<'a>) -> Self {
        Self { repo, tokens }
    }

    pub async fn create_user(
        &self,
        NewUser {
            display_name,
            username,
            email,
            password,
            role,
        }: NewUser,
    ) -> DbResult<UserModel> {
        let salt = SaltString::generate(OsRng);
        let password_hash = Argon2::default()
            .hash_password(password.as_bytes(), &salt)
            .map_err(|error| DbError::PasswordHashError(error.to_string()))?
            .to_string();

        self.repo
            .insert_one(InsertUserModel {
                created_at: Utc::now(),
                updated_at: None,
                display_name,
                username,
                email,
                password_hash: Some(password_hash),
                role,
            })
            .await
    }

    pub async fn authenticate(
        &self,
        username: &str,
        password: &str,
    ) -> DbResult<Option<UserModel>> {
        let Some(user) = self.repo.get_by_username(username).await? else {
            return Ok(None);
        };

        let Some(password_hash) = user.password_hash.as_ref() else {
            return Ok(None);
        };

        let parsed_hash = PasswordHash::new(password_hash)
            .map_err(|error| DbError::PasswordHashError(error.to_string()))?;

        if Argon2::default()
            .verify_password(password.as_bytes(), &parsed_hash)
            .is_ok()
        {
            Ok(Some(user))
        } else {
            Ok(None)
        }
    }

    pub async fn issue_refresh_token(&self, user_id: &UserId) -> DbResult<(String, DateTime<Utc>)> {
        let token = Self::new_refresh_token();
        let created_at = Utc::now();
        let expires_at = created_at + TimeDelta::from_std(REFRESH_TOKEN_LIFETIME).unwrap();

        let _ = self
            .tokens
            .insert_one(InsertRefreshTokenModel {
                user_id: user_id.clone(),
                token_hash: Self::hash_token(&token),
                created_at,
                expires_at,
            })
            .await?;

        Ok((token, expires_at))
    }

    pub async fn rotate_refresh_token(
        &self,
        token: &str,
    ) -> DbResult<Option<(UserModel, (String, DateTime<Utc>))>> {
        let Some(existing) = self.tokens.get_by_hash(&Self::hash_token(token)).await? else {
            return Ok(None);
        };

        if existing.expires_at <= Utc::now() {
            let _ = self.tokens.delete_one(&existing.id).await?;
            return Ok(None);
        }

        let Some(user) = self.repo.get_by_id(&existing.user_id).await? else {
            let _ = self.tokens.delete_one(&existing.id).await?;
            return Ok(None);
        };

        let _ = self.tokens.delete_one(&existing.id).await?;
        let new_token = self.issue_refresh_token(&existing.user_id).await?;

        Ok(Some((user, new_token)))
    }

    pub async fn revoke_refresh_token(&self, token: &str) -> DbResult<u64> {
        let Some(existing) = self.tokens.get_by_hash(&Self::hash_token(token)).await? else {
            return Ok(0);
        };

        self.tokens.delete_one(&existing.id).await
    }

    fn new_refresh_token() -> String {
        let mut bytes = [0u8; 32];
        OsRng.fill_bytes(&mut bytes);

        URL_SAFE_NO_PAD.encode(bytes)
    }

    fn hash_token(token: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(token.as_bytes());

        URL_SAFE_NO_PAD.encode(hasher.finalize())
    }
}
