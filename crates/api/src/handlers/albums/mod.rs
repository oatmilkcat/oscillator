pub mod models;

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::get,
};
use axum_valid::Valid;
use chrono::{DateTime, Utc};
use serde::Deserialize;
use validator::Validate;

use domain::{
    album::models::{InsertAlbumModel, UpdateAlbumModel},
    user::models::{Library, Permission, Write},
};

use crate::{ApiResult, auth::extractor::Auth, context::ApiContext, errors::ApiError};

pub fn router() -> Router<ApiContext> {
    Router::new()
        .route("/", get(list_albums).post(create_album))
        .route(
            "/{album_id}",
            get(get_album_by_id).put(update_album).delete(delete_album),
        )
}

#[derive(Debug, Validate, Deserialize)]
pub struct GetAlbumByIdPathParams {
    #[validate(length(min = 24, max = 24))]
    pub album_id: String,
}

#[derive(Debug, Validate, Deserialize)]
pub struct CreateAlbumRequest {
    album_type: models::AlbumType,

    #[validate(length(min = 1, max = 200))]
    title: String,

    release_date: DateTime<Utc>,
}

#[derive(Debug, Validate, Deserialize)]
pub struct UpdateAlbumRequest {
    album_type: models::AlbumType,

    #[validate(length(min = 1, max = 200))]
    title: String,

    release_date: DateTime<Utc>,
}

async fn list_albums(State(ctx): State<ApiContext>) -> ApiResult<Json<Vec<models::FullAlbum>>> {
    let album_service = ctx.album_service();
    let albums = album_service.get_all().await?;

    Ok(Json(
        albums.into_iter().map(models::FullAlbum::from).collect(),
    ))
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

async fn create_album(
    State(ctx): State<ApiContext>,
    _perm: Permission<Write, Library>,
    Auth { user_id, .. }: Auth,
    Valid(Json(body)): Valid<Json<CreateAlbumRequest>>,
) -> ApiResult<(StatusCode, Json<models::FullAlbum>)> {
    let album_service = ctx.album_service();
    let album = album_service
        .create_one(InsertAlbumModel {
            created_at: Utc::now(),
            created_by: user_id.clone(),
            updated_at: None,
            updated_by: None,
            album_type: body.album_type.into(),
            title: body.title,
            release_date: body.release_date,
        })
        .await?;

    Ok((StatusCode::CREATED, Json(models::FullAlbum::from(album))))
}

async fn update_album(
    State(ctx): State<ApiContext>,
    _perm: Permission<Write, Library>,
    Auth { user_id, .. }: Auth,
    Valid(Path(GetAlbumByIdPathParams { album_id })): Valid<Path<GetAlbumByIdPathParams>>,
    Valid(Json(body)): Valid<Json<UpdateAlbumRequest>>,
) -> ApiResult<Json<models::FullAlbum>> {
    let album_service = ctx.album_service();
    let maybe_album = album_service
        .update_one(
            &album_id,
            UpdateAlbumModel {
                album_type: body.album_type.into(),
                title: body.title,
                release_date: body.release_date,
            },
            user_id.as_ref(),
        )
        .await?;
    let Some(updated) = maybe_album else {
        return Err(ApiError::EntityNotFound);
    };

    let maybe_album = album_service.get_by_id(&updated.id).await?;
    let Some(album) = maybe_album else {
        return Err(ApiError::EntityNotFound);
    };

    Ok(Json(album.into()))
}

async fn delete_album(
    State(ctx): State<ApiContext>,
    _perm: Permission<Write, Library>,
    Auth { .. }: Auth,
    Valid(Path(GetAlbumByIdPathParams { album_id })): Valid<Path<GetAlbumByIdPathParams>>,
) -> ApiResult<StatusCode> {
    let album_service = ctx.album_service();
    let deleted = album_service.delete_one(&album_id).await?;

    if deleted == 0 {
        return Err(ApiError::EntityNotFound);
    }

    Ok(StatusCode::NO_CONTENT)
}
