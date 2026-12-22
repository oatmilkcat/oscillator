use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::prelude::FromRow;

use crate::user::models::UserId;

pub type ArtistId = String;

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct ArtistModel {
    pub id: ArtistId,
    pub created_at: DateTime<Utc>,
    pub created_by: Option<UserId>,
    pub updated_at: Option<DateTime<Utc>>,
    pub updated_by: Option<UserId>,
    pub name: String,
    pub description: Option<String>,
    #[sqlx(default)]
    pub images: sqlx::types::Json<Vec<ArtistImageModel>>,
}

#[derive(Debug)]
pub struct InsertArtistModel {
    pub created_at: DateTime<Utc>,
    pub created_by: Option<UserId>,
    pub updated_at: Option<DateTime<Utc>>,
    pub updated_by: Option<UserId>,
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug)]
pub struct UpdateArtistModel {
    pub name: String,
    pub description: Option<String>,
}

pub type ArtistImageId = String;

#[derive(Debug, Clone, FromRow, sqlx::Type, Serialize, Deserialize)]
pub struct ArtistImageModel {
    pub id: ArtistImageId,
    pub created_at: DateTime<Utc>,
    pub created_by: Option<UserId>,
    pub updated_at: Option<DateTime<Utc>>,
    pub updated_by: Option<UserId>,
    pub width_px: i32,
    pub height_px: i32,
    pub url: String,
}
