use crate::{
    DbResult,
    album::{
        models::{AlbumId, AlbumModel},
        repository::AlbumRepo,
    },
};

#[derive(Debug, Clone)]
pub struct AlbumService<'a> {
    repo: AlbumRepo<'a>,
}

impl<'a> AlbumService<'a> {
    pub fn new(repo: AlbumRepo<'a>) -> Self {
        Self { repo }
    }

    pub async fn get_by_id(&self, album_id: &AlbumId) -> DbResult<Option<AlbumModel>> {
        self.repo.get_by_id(album_id).await
    }
}
