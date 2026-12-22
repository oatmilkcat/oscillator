use db;
use domain::{
    album::{repository::AlbumRepo, service::AlbumService},
    artist::{repository::ArtistRepo, service::ArtistService},
    auth::service::AuthService,
    refresh_token::repository::RefreshTokenRepo,
    user::{repository::UserRepo, service::UserService},
};

#[derive(Debug, Clone)]
pub struct ApiContext {
    pub db: db::Connection,
    pub jwt_secret: String,
}

impl ApiContext {
    pub fn album_service(&self) -> AlbumService<'_> {
        let repo = AlbumRepo::new(&self.db);
        AlbumService::new(repo)
    }

    pub fn artist_service(&self) -> ArtistService<'_> {
        let repo = ArtistRepo::new(&self.db);
        ArtistService::new(repo)
    }

    pub fn auth_service(&self) -> AuthService<'_> {
        let repo = UserRepo::new(&self.db);
        let tokens = RefreshTokenRepo::new(&self.db);
        AuthService::new(repo, tokens)
    }

    pub fn user_service(&self) -> UserService<'_> {
        let repo = UserRepo::new(&self.db);
        UserService::new(repo)
    }
}
