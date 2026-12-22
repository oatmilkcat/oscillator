use std::ops::Deref;

use const_format::formatcp;

use db::Connection;

use super::models::AlbumModel;
use crate::{
    DbResult,
    album::models::{InsertAlbumModel, UpdateAlbumModel},
    user::models::UserId,
};

const ALBUM_SELECTS: &str = r#"
    albums.id,
    albums.created_at,
    albums.created_by,
    albums.updated_at,
    albums.updated_by,
    albums.album_type,
    albums.title,
    albums.release_date
"#;

const ALBUM_SELECTS_WITH_IMAGES: &str = formatcp!(
    r#"
    {ALBUM_SELECTS},
    COALESCE(
        JSON_AGG(images.*) FILTER (WHERE images.id IS NOT NULL),
        '[]'
    )::jsonb AS images
    "#
);

const ALBUM_ARTISTS_SELECT: &str = formatcp!(
    r#"
    COALESCE(
        JSON_AGG(artists.*) FILTER (WHERE artists.id IS NOT NULL),
        '[]'
    )::jsonb AS artists
    "#
);

const ALBUM_IMAGES_JOIN: &str = r#"
    LEFT OUTER JOIN album_images ON album_images.album_id = albums.id
    LEFT OUTER JOIN images ON images.id = album_images.image_id
"#;

const ALBUM_ARTISTS_JOIN: &str = r#"
    LEFT OUTER JOIN artist_albums ON artist_albums.album_id = albums.id
    LEFT OUTER JOIN artists ON artists.id = artist_albums.artist_id
"#;

#[derive(Debug, Clone)]
pub struct AlbumRepo<'a> {
    conn: &'a Connection,
}

impl<'a> AlbumRepo<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub async fn get_all(&self) -> DbResult<Vec<AlbumModel>> {
        const QUERY: &str = formatcp!(
            r#"
                SELECT
                    {ALBUM_SELECTS_WITH_IMAGES},
                    {ALBUM_ARTISTS_SELECT}
                FROM albums
                    {ALBUM_IMAGES_JOIN}
                    {ALBUM_ARTISTS_JOIN}
                GROUP BY albums.id
                ORDER BY albums.created_at DESC
                LIMIT 50
            "#
        );

        let albums = sqlx::query_as::<_, AlbumModel>(QUERY)
            .fetch_all(self.conn.deref())
            .await?;

        Ok(albums)
    }

    pub async fn get_by_id(&self, id: &str) -> DbResult<Option<AlbumModel>> {
        const QUERY: &str = formatcp!(
            r#"
                SELECT
                    {ALBUM_SELECTS_WITH_IMAGES},
                    {ALBUM_ARTISTS_SELECT}
                FROM albums
                    {ALBUM_IMAGES_JOIN}
                    {ALBUM_ARTISTS_JOIN}
                WHERE albums.id = $1
                GROUP BY albums.id
                LIMIT 1;
            "#
        );

        let maybe_album = sqlx::query_as::<_, AlbumModel>(QUERY)
            .bind(id)
            .fetch_optional(self.conn.deref())
            .await?;

        Ok(maybe_album)
    }

    pub async fn get_by_artist_id(&self, artist_id: &str) -> DbResult<Vec<AlbumModel>> {
        const QUERY: &str = formatcp!(
            r#"
                SELECT
                    {ALBUM_SELECTS_WITH_IMAGES},
                    {ALBUM_ARTISTS_SELECT}
                FROM artist_albums
                    LEFT JOIN albums ON albums.id = artist_albums.album_id
                    {ALBUM_IMAGES_JOIN}
                    {ALBUM_ARTISTS_JOIN}
                WHERE artist_albums.artist_id = $1
                GROUP BY albums.id
                LIMIT 50
            "#
        );

        let maybe_albums = sqlx::query_as::<_, AlbumModel>(QUERY)
            .bind(artist_id)
            .fetch_all(self.conn.deref())
            .await?;

        Ok(maybe_albums)
    }

    pub async fn insert_one(
        &self,
        InsertAlbumModel {
            created_at,
            created_by,
            updated_at,
            updated_by,
            album_type,
            title,
            release_date,
        }: InsertAlbumModel,
    ) -> DbResult<AlbumModel> {
        const QUERY: &str = formatcp!(
            r#"
                INSERT INTO albums
                    (id, created_at, created_by, updated_at, updated_by, album_type, title, release_date)
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
                RETURNING {ALBUM_SELECTS}, '[]'::jsonb as images
            "#
        );

        let id = cuid2::create_id();

        let album = sqlx::query_as::<_, AlbumModel>(QUERY)
            .bind(&id)
            .bind(created_at)
            .bind(&created_by)
            .bind(updated_at)
            .bind(&updated_by)
            .bind(&album_type)
            .bind(&title)
            .bind(release_date)
            .fetch_one(self.conn.deref())
            .await?;

        Ok(album)
    }

    pub async fn update_one(
        &self,
        id: &str,
        UpdateAlbumModel {
            album_type,
            title,
            release_date,
        }: UpdateAlbumModel,
        user_id: Option<&UserId>,
    ) -> DbResult<Option<AlbumModel>> {
        const QUERY: &str = formatcp!(
            r#"
                UPDATE albums
                SET
                    updated_at = NOW(),
                    updated_by = $2,
                    album_type = $3,
                    title = $4,
                    release_date = $5
                WHERE albums.id = $1
                RETURNING {ALBUM_SELECTS}, '[]'::jsonb AS images, '[]'::jsonb AS artists
            "#
        );

        let maybe_album = sqlx::query_as::<_, AlbumModel>(QUERY)
            .bind(id)
            .bind(user_id)
            .bind(&album_type)
            .bind(&title)
            .bind(release_date)
            .fetch_optional(self.conn.deref())
            .await?;

        Ok(maybe_album)
    }

    pub async fn delete_one(&self, id: &str) -> DbResult<u64> {
        let result = sqlx::query("DELETE FROM albums WHERE id = $1")
            .bind(id)
            .execute(self.conn.deref())
            .await?;

        Ok(result.rows_affected())
    }
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, Local};
    use tokio;

    use super::*;
    use db::connection::get_connection;

    #[tokio::test]
    async fn test_get_by_id() {
        let conn = get_connection(&std::env::var("POSTGRES_URL").unwrap_or_default()).await;
        let repo = AlbumRepo::new(&conn);

        let new_album = repo
            .insert_one(InsertAlbumModel {
                created_at: Local::now().to_utc(),
                created_by: None,
                updated_at: None,
                updated_by: None,
                album_type: crate::album::models::AlbumType::Album,
                title: "Test".into(),
                release_date: DateTime::default(),
            })
            .await
            .unwrap();
        println!("{:?}", new_album);

        println!(
            "{:?}",
            repo.get_by_id("ar4jn49d9n4wmv8b97vpe3bl").await.unwrap()
        );
    }
}
