use db;
use domain::album::{repository::AlbumRepo, service::AlbumService};

#[derive(Debug, Clone)]
pub struct ApiContext {
    pub db: db::Connection,
}

impl ApiContext {
    pub fn album_service(&self) -> AlbumService<'_> {
        let repo = AlbumRepo::new(&self.db);
        AlbumService::new(repo)
    }
}
