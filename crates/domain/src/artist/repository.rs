use std::ops::Deref;

use db::Connection;

use super::models::ArtistModel;
use crate::{DbResult, artist::models::InsertArtistModel};

#[derive(Debug)]
pub struct ArtistRepo<'a> {
    conn: &'a Connection,
}

impl<'a> ArtistRepo<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub async fn get_by_id(&self, id: &str) -> DbResult<Option<ArtistModel>> {
        let maybe_artist = sqlx::query_as::<_, ArtistModel>(
            r#"
                SELECT artists.*, ARRAY_AGG(images.*) AS "artist_images: Vec<ArtistImageModel>" 
                FROM artists
                    LEFT OUTER JOIN artist_images ON artist_images.artist_id = artists.id
                    LEFT OUTER JOIN images ON images.id = artist_images.image_id
                WHERE artists.id = $1 GROUP BY albums.id;
            "#,
        )
        .bind(id)
        .fetch_optional(self.conn.deref())
        .await?;

        Ok(maybe_artist)
    }

    pub async fn insert_one(
        &self,
        InsertArtistModel {
            created_at,
            created_by,
            updated_at,
            updated_by,
            name,
            description,
        }: InsertArtistModel,
    ) -> DbResult<ArtistModel> {
        let id = cuid2::create_id();

        let artist = sqlx::query_as::<_, ArtistModel>(
            r#"
                INSERT INTO artists
                    (id, created_at, created_by, updated_at, updated_by, name, description)
                VALUES ($1, $2, $3, $4, $5, $6, $7)
                RETURNING *
            "#,
        )
        .bind(&id)
        .bind(created_at)
        .bind(&created_by)
        .bind(updated_at)
        .bind(&updated_by)
        .bind(name)
        .bind(description)
        .fetch_one(self.conn.deref())
        .await?;

        Ok(artist)
    }
}
