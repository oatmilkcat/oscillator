use crate::{
    DbResult,
    artist::{
        models::{ArtistId, ArtistModel, InsertArtistModel, UpdateArtistModel},
        repository::ArtistRepo,
    },
    user::models::UserId,
};

#[derive(Debug, Clone)]
pub struct ArtistService<'a> {
    repo: ArtistRepo<'a>,
}

impl<'a> ArtistService<'a> {
    pub fn new(repo: ArtistRepo<'a>) -> Self {
        Self { repo }
    }

    pub async fn get_all(&self) -> DbResult<Vec<ArtistModel>> {
        self.repo.get_all().await
    }

    pub async fn get_by_id(&self, artist_id: &ArtistId) -> DbResult<Option<ArtistModel>> {
        self.repo.get_by_id(artist_id).await
    }

    pub async fn create_one(&self, artist: InsertArtistModel) -> DbResult<ArtistModel> {
        self.repo.insert_one(artist).await
    }

    pub async fn update_one(
        &self,
        artist_id: &ArtistId,
        update: UpdateArtistModel,
        user_id: Option<&UserId>,
    ) -> DbResult<Option<ArtistModel>> {
        self.repo.update_one(artist_id, update, user_id).await
    }

    pub async fn delete_one(&self, artist_id: &ArtistId) -> DbResult<u64> {
        self.repo.delete_one(artist_id).await
    }
}
