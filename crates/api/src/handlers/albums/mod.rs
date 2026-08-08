pub mod models;

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::get,
};
use axum_valid::Valid;
use serde::Deserialize;
use validator::Validate;

use crate::{ApiResult, auth::extractor::Auth, context::ApiContext, errors::ApiError};

pub fn router() -> Router<ApiContext> {
    Router::new().route("/{album_id}", get(get_album_by_id))
}

#[derive(Debug, Validate, Deserialize)]
pub struct GetAlbumByIdPathParams {
    #[validate(length(min = 24, max = 24))]
    pub album_id: String,
}

async fn get_album_by_id(
    State(ctx): State<ApiContext>,
    Auth { .. }: Auth,
    Valid(Path(GetAlbumByIdPathParams { album_id })): Valid<Path<GetAlbumByIdPathParams>>,
) -> ApiResult<Json<models::FullAlbum>> {
    let album_service = ctx.album_service();
    let maybe_album = album_service.get_by_id(&album_id).await?;
    let Some(album) = maybe_album else {
        return Err(ApiError::EntityNotFound);
    };

    Ok(Json(album.into()))
}
