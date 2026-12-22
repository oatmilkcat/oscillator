use std::ops::Deref;

use const_format::formatcp;

use db::Connection;

use super::models::ArtistModel;
use crate::{
    DbResult,
    artist::models::{InsertArtistModel, UpdateArtistModel},
    user::models::UserId,
};

const ARTIST_IMAGES_SELECT: &str = formatcp!(
    r#"
    COALESCE(
        JSON_AGG(images.*) FILTER (WHERE images.id IS NOT NULL),
        '[]'
    )::jsonb AS images
    "#
);

const ARTIST_IMAGES_JOIN: &str = r#"
    LEFT OUTER JOIN artist_images ON artist_images.artist_id = artists.id
    LEFT OUTER JOIN images ON images.id = artist_images.image_id
"#;

#[derive(Debug, Clone)]
pub struct ArtistRepo<'a> {
    conn: &'a Connection,
}

impl<'a> ArtistRepo<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub async fn get_all(&self) -> DbResult<Vec<ArtistModel>> {
        const QUERY: &str = formatcp!(
            r#"
                SELECT
                    artists.*,
                    {ARTIST_IMAGES_SELECT}
                FROM artists
                    {ARTIST_IMAGES_JOIN}
                GROUP BY artists.id
                ORDER BY artists.created_at DESC
                LIMIT 50
            "#
        );

        let artists = sqlx::query_as::<_, ArtistModel>(QUERY)
            .fetch_all(self.conn.deref())
            .await?;

        Ok(artists)
    }

    pub async fn get_by_id(&self, id: &str) -> DbResult<Option<ArtistModel>> {
        const QUERY: &str = formatcp!(
            r#"
                SELECT
                    artists.*,
                    {ARTIST_IMAGES_SELECT}
                FROM artists
                    {ARTIST_IMAGES_JOIN}
                WHERE artists.id = $1
                GROUP BY artists.id
                LIMIT 1
            "#
        );

        let maybe_artist = sqlx::query_as::<_, ArtistModel>(QUERY)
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

    pub async fn update_one(
        &self,
        id: &str,
        UpdateArtistModel { name, description }: UpdateArtistModel,
        user_id: Option<&UserId>,
    ) -> DbResult<Option<ArtistModel>> {
        const QUERY: &str = formatcp!(
            r#"
                UPDATE artists
                SET
                    updated_at = NOW(),
                    updated_by = $2,
                    name = $3,
                    description = $4
                WHERE artists.id = $1
                RETURNING artists.*, '[]'::jsonb AS images
            "#
        );

        let maybe_artist = sqlx::query_as::<_, ArtistModel>(QUERY)
            .bind(id)
            .bind(user_id)
            .bind(&name)
            .bind(&description)
            .fetch_optional(self.conn.deref())
            .await?;

        Ok(maybe_artist)
    }

    pub async fn delete_one(&self, id: &str) -> DbResult<u64> {
        let result = sqlx::query("DELETE FROM artists WHERE id = $1")
            .bind(id)
            .execute(self.conn.deref())
            .await?;

        Ok(result.rows_affected())
    }
}
