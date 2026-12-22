use crate::{
    DbResult,
    album::{
        models::{AlbumId, AlbumModel, InsertAlbumModel, UpdateAlbumModel},
        repository::AlbumRepo,
    },
    user::models::UserId,
};

#[derive(Debug, Clone)]
pub struct AlbumService<'a> {
    repo: AlbumRepo<'a>,
}

impl<'a> AlbumService<'a> {
    pub fn new(repo: AlbumRepo<'a>) -> Self {
        Self { repo }
    }

    pub async fn get_all(&self) -> DbResult<Vec<AlbumModel>> {
        self.repo.get_all().await
    }

    pub async fn get_by_id(&self, album_id: &AlbumId) -> DbResult<Option<AlbumModel>> {
        self.repo.get_by_id(album_id).await
    }

    pub async fn get_by_artist_id(&self, artist_id: &str) -> DbResult<Vec<AlbumModel>> {
        self.repo.get_by_artist_id(artist_id).await
    }

    pub async fn create_one(&self, album: InsertAlbumModel) -> DbResult<AlbumModel> {
        self.repo.insert_one(album).await
    }

    pub async fn update_one(
        &self,
        album_id: &AlbumId,
        update: UpdateAlbumModel,
        user_id: Option<&UserId>,
    ) -> DbResult<Option<AlbumModel>> {
        self.repo.update_one(album_id, update, user_id).await
    }

    pub async fn delete_one(&self, album_id: &AlbumId) -> DbResult<u64> {
        self.repo.delete_one(album_id).await
    }
}
