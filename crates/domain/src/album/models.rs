use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::prelude::FromRow;

use crate::{artist::models::ArtistModel, user::models::UserId};

#[derive(Debug, sqlx::Type)]
#[sqlx(type_name = "album_type")]
#[sqlx(rename_all = "snake_case")]
pub enum AlbumType {
    Album,
    Single,
    ExtendedPlay,
    Compilation,
    Other,
}

pub type AlbumId = String;

#[derive(Debug, FromRow)]
pub struct AlbumModel {
    pub id: AlbumId,
    pub created_at: DateTime<Utc>,
    pub created_by: Option<UserId>,
    pub updated_at: Option<DateTime<Utc>>,
    pub updated_by: Option<UserId>,
    pub album_type: AlbumType,
    pub title: String,
    pub release_date: DateTime<Utc>,
    pub images: sqlx::types::Json<Vec<AlbumImageModel>>,
    pub artists: sqlx::types::Json<Vec<ArtistModel>>,
}

#[derive(Debug)]
pub struct InsertAlbumModel {
    pub created_at: DateTime<Utc>,
    pub created_by: Option<UserId>,
    pub updated_at: Option<DateTime<Utc>>,
    pub updated_by: Option<UserId>,
    pub album_type: AlbumType,
    pub title: String,
    pub release_date: DateTime<Utc>,
}

#[derive(Debug)]
pub struct UpdateAlbumModel {
    pub album_type: AlbumType,
    pub title: String,
    pub release_date: DateTime<Utc>,
}

pub type AlbumImageId = String;

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct AlbumImageModel {
    pub id: AlbumImageId,
    pub created_at: DateTime<Utc>,
    pub created_by: Option<UserId>,
    pub updated_at: Option<DateTime<Utc>>,
    pub updated_by: Option<UserId>,
    pub width_px: i32,
    pub height_px: i32,
    pub url: String,
}
