pub mod models;

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::get,
};
use axum_valid::Valid;
use chrono::Utc;
use serde::Deserialize;
use validator::Validate;

use domain::{
    artist::models::{InsertArtistModel, UpdateArtistModel},
    user::models::{Library, Permission, Write},
};

use crate::{ApiResult, auth::extractor::Auth, context::ApiContext, errors::ApiError};

pub fn router() -> Router<ApiContext> {
    Router::new()
        .route("/", get(list_artists).post(create_artist))
        .route(
            "/{artist_id}",
            get(get_artist_by_id)
                .put(update_artist)
                .delete(delete_artist),
        )
}

#[derive(Debug, Validate, Deserialize)]
pub struct GetArtistByIdPathParams {
    #[validate(length(min = 24, max = 24))]
    pub artist_id: String,
}

#[derive(Debug, Validate, Deserialize)]
pub struct CreateArtistRequest {
    #[validate(length(min = 1, max = 200))]
    name: String,

    #[validate(length(max = 1000))]
    description: Option<String>,
}

#[derive(Debug, Validate, Deserialize)]
pub struct UpdateArtistRequest {
    #[validate(length(min = 1, max = 200))]
    name: String,

    #[validate(length(max = 1000))]
    description: Option<String>,
}

async fn list_artists(State(ctx): State<ApiContext>) -> ApiResult<Json<Vec<models::Artist>>> {
    let artist_service = ctx.artist_service();
    let artists = artist_service.get_all().await?;

    Ok(Json(
        artists.into_iter().map(models::Artist::from).collect(),
    ))
}

async fn get_artist_by_id(
    State(ctx): State<ApiContext>,
    Auth { .. }: Auth,
    Valid(Path(GetArtistByIdPathParams { artist_id })): Valid<Path<GetArtistByIdPathParams>>,
) -> ApiResult<Json<models::Artist>> {
    let artist_service = ctx.artist_service();
    let maybe_artist = artist_service.get_by_id(&artist_id).await?;
    let Some(artist) = maybe_artist else {
        return Err(ApiError::EntityNotFound);
    };

    Ok(Json(artist.into()))
}

async fn create_artist(
    State(ctx): State<ApiContext>,
    _perm: Permission<Write, Library>,
    Auth { user_id, .. }: Auth,
    Valid(Json(body)): Valid<Json<CreateArtistRequest>>,
) -> ApiResult<(StatusCode, Json<models::Artist>)> {
    let artist_service = ctx.artist_service();
    let artist = artist_service
        .create_one(InsertArtistModel {
            created_at: Utc::now(),
            created_by: user_id.clone(),
            updated_at: None,
            updated_by: None,
            name: body.name,
            description: body.description,
        })
        .await?;

    Ok((StatusCode::CREATED, Json(models::Artist::from(artist))))
}

async fn update_artist(
    State(ctx): State<ApiContext>,
    _perm: Permission<Write, Library>,
    Auth { user_id, .. }: Auth,
    Valid(Path(GetArtistByIdPathParams { artist_id })): Valid<Path<GetArtistByIdPathParams>>,
    Valid(Json(body)): Valid<Json<UpdateArtistRequest>>,
) -> ApiResult<Json<models::Artist>> {
    let artist_service = ctx.artist_service();
    let maybe_artist = artist_service
        .update_one(
            &artist_id,
            UpdateArtistModel {
                name: body.name,
                description: body.description,
            },
            user_id.as_ref(),
        )
        .await?;
    let Some(updated) = maybe_artist else {
        return Err(ApiError::EntityNotFound);
    };

    let maybe_artist = artist_service.get_by_id(&updated.id).await?;
    let Some(artist) = maybe_artist else {
        return Err(ApiError::EntityNotFound);
    };

    Ok(Json(artist.into()))
}

async fn delete_artist(
    State(ctx): State<ApiContext>,
    _perm: Permission<Write, Library>,
    Auth { .. }: Auth,
    Valid(Path(GetArtistByIdPathParams { artist_id })): Valid<Path<GetArtistByIdPathParams>>,
) -> ApiResult<StatusCode> {
    let artist_service = ctx.artist_service();
    let deleted = artist_service.delete_one(&artist_id).await?;

    if deleted == 0 {
        return Err(ApiError::EntityNotFound);
    }

    Ok(StatusCode::NO_CONTENT)
}
