pub mod models;

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::get,
};
use axum_valid::Valid;
use serde::Deserialize;
use validator::Validate;

use domain::{
    auth::service::NewUser,
    user::models::{Permission, UpdateUserModel, UserRole, Users, Write},
};

use crate::{
    ApiResult,
    context::ApiContext,
    errors::ApiError,
    handlers::auth::{USERNAME_REGEX, validate_password},
};

pub fn router() -> Router<ApiContext> {
    Router::new()
        .route("/", get(list_users).post(create_user))
        .route(
            "/{user_id}",
            get(get_user_by_id).put(update_user).delete(delete_user),
        )
}

#[derive(Debug, Validate, Deserialize)]
pub struct GetUserByIdPathParams {
    #[validate(length(min = 24, max = 24))]
    pub user_id: String,
}

#[derive(Debug, Validate, Deserialize)]
pub struct CreateUserRequest {
    #[validate(length(max = 30))]
    display_name: Option<String>,

    #[validate(email)]
    email: String,

    #[validate(length(min = 1, max = 20), regex(path = *USERNAME_REGEX))]
    username: String,

    #[validate(length(min = 16, max = 512), custom(function = "validate_password"))]
    password: String,

    role: Option<UserRole>,
}

#[derive(Debug, Validate, Deserialize)]
pub struct UpdateUserRequest {
    #[validate(length(max = 30))]
    display_name: Option<String>,

    #[validate(length(min = 1, max = 20), regex(path = *USERNAME_REGEX))]
    username: String,

    #[validate(email)]
    email: String,

    role: UserRole,
}

async fn list_users(State(ctx): State<ApiContext>) -> ApiResult<Json<Vec<models::User>>> {
    let user_service = ctx.user_service();
    let users = user_service.get_all().await?;

    Ok(Json(users.into_iter().map(models::User::from).collect()))
}

async fn get_user_by_id(
    State(ctx): State<ApiContext>,
    Valid(Path(GetUserByIdPathParams { user_id })): Valid<Path<GetUserByIdPathParams>>,
) -> ApiResult<Json<models::User>> {
    let user_service = ctx.user_service();
    let maybe_user = user_service.get_by_id(&user_id).await?;
    let Some(user) = maybe_user else {
        return Err(ApiError::EntityNotFound);
    };

    Ok(Json(user.into()))
}

async fn create_user(
    State(ctx): State<ApiContext>,
    _perm: Permission<Write, Users>,
    Valid(Json(body)): Valid<Json<CreateUserRequest>>,
) -> ApiResult<(StatusCode, Json<models::User>)> {
    let auth_service = ctx.auth_service();
    let user = auth_service
        .create_user(NewUser {
            display_name: body.display_name,
            username: body.username,
            email: body.email,
            password: body.password,
            role: body.role.unwrap_or(UserRole::User),
        })
        .await?;

    Ok((StatusCode::CREATED, Json(user.into())))
}

async fn update_user(
    State(ctx): State<ApiContext>,
    _perm: Permission<Write, Users>,
    Valid(Path(GetUserByIdPathParams { user_id })): Valid<Path<GetUserByIdPathParams>>,
    Valid(Json(body)): Valid<Json<UpdateUserRequest>>,
) -> ApiResult<Json<models::User>> {
    let user_service = ctx.user_service();
    let maybe_user = user_service
        .update_one(
            &user_id,
            UpdateUserModel {
                display_name: body.display_name,
                username: body.username,
                email: body.email,
                role: body.role,
            },
        )
        .await?;
    let Some(user) = maybe_user else {
        return Err(ApiError::EntityNotFound);
    };

    Ok(Json(user.into()))
}

async fn delete_user(
    State(ctx): State<ApiContext>,
    _perm: Permission<Write, Users>,
    Valid(Path(GetUserByIdPathParams { user_id })): Valid<Path<GetUserByIdPathParams>>,
) -> ApiResult<StatusCode> {
    let user_service = ctx.user_service();
    let deleted = user_service.delete_one(&user_id).await?;

    if deleted == 0 {
        return Err(ApiError::EntityNotFound);
    }

    Ok(StatusCode::NO_CONTENT)
}
