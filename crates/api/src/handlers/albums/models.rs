use chrono::{DateTime, Utc};
use domain::album::models::{AlbumImageModel, AlbumModel, AlbumType as AlbumModelType};
use serde::{Deserialize, Serialize};

use crate::handlers::artists::models::Artist;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlbumType {
    Album,
    Single,
    ExtendedPlay,
    Compilation,
    Other,
}

impl From<AlbumModelType> for AlbumType {
    fn from(value: AlbumModelType) -> Self {
        match value {
            AlbumModelType::Album => AlbumType::Album,
            AlbumModelType::Single => AlbumType::Single,
            AlbumModelType::ExtendedPlay => AlbumType::ExtendedPlay,
            AlbumModelType::Compilation => AlbumType::Compilation,
            AlbumModelType::Other => AlbumType::Other,
        }
    }
}

impl From<AlbumType> for AlbumModelType {
    fn from(value: AlbumType) -> Self {
        match value {
            AlbumType::Album => AlbumModelType::Album,
            AlbumType::Single => AlbumModelType::Single,
            AlbumType::ExtendedPlay => AlbumModelType::ExtendedPlay,
            AlbumType::Compilation => AlbumModelType::Compilation,
            AlbumType::Other => AlbumModelType::Other,
        }
    }
}

pub type AlbumId = String;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Album {
    pub id: AlbumId,
    pub created_at: DateTime<Utc>,
    pub created_by: Option<String>,
    pub updated_at: Option<DateTime<Utc>>,
    pub updated_by: Option<String>,
    pub album_type: AlbumType,
    pub title: String,
    pub release_date: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FullAlbum {
    #[serde(flatten)]
    pub album: Album,
    pub artists: Vec<Artist>,
    pub images: Vec<AlbumImage>,
}

impl From<AlbumModel> for Album {
    fn from(value: AlbumModel) -> Self {
        Self {
            id: value.id,
            created_at: value.created_at,
            created_by: value.created_by,
            updated_at: value.updated_at,
            updated_by: value.updated_by,
            album_type: value.album_type.into(),
            title: value.title,
            release_date: value.release_date,
        }
    }
}

impl From<AlbumModel> for FullAlbum {
    fn from(value: AlbumModel) -> Self {
        let sqlx::types::Json(images) = value.images;
        let sqlx::types::Json(artists) = value.artists;

        Self {
            album: Album {
                id: value.id,
                created_at: value.created_at,
                created_by: value.created_by,
                updated_at: value.updated_at,
                updated_by: value.updated_by,
                album_type: value.album_type.into(),
                title: value.title,
                release_date: value.release_date,
            },
            artists: artists.into_iter().map(Artist::from).collect(),
            images: images.into_iter().map(AlbumImage::from).collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlbumImage {
    pub url: String,
    pub width_px: u32,
    pub height_px: u32,
}

impl From<AlbumImageModel> for AlbumImage {
    fn from(value: AlbumImageModel) -> Self {
        Self {
            url: value.url,
            width_px: value.width_px.max(0) as u32,
            height_px: value.height_px.max(0) as u32,
        }
    }
}
