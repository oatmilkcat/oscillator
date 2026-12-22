use std::sync::LazyLock;

use axum::{Json, Router, extract::State, http::StatusCode, routing::post};
use axum_valid::Valid;
use chrono::{DateTime, Utc};
use regex::Regex;
use serde::{Deserialize, Serialize};
use validator::{Validate, ValidationError};

use domain::{
    auth::service::NewUser,
    user::models::{UserModel, UserRole},
};

use crate::{
    ApiResult,
    auth::{extractor::Auth, jwt},
    context::ApiContext,
    errors::ApiError,
    handlers::users::models::User,
};

pub fn router() -> Router<ApiContext> {
    Router::new()
        .route("/authenticate", post(authenticate))
        .route("/register", post(register))
        .route("/refresh", post(refresh))
        .route("/logout", post(logout))
}

pub(crate) static USERNAME_REGEX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-zA-Z0-9][a-zA-Z0-9-_.]*$").unwrap());

pub(crate) fn validate_password(password: &str) -> Result<(), ValidationError> {
    let has_uppercase = password.chars().any(|c| c.is_ascii_uppercase());
    let has_lowercase = password.chars().any(|c| c.is_ascii_lowercase());
    let has_digit = password.chars().any(|c| c.is_ascii_digit());

    if has_uppercase && has_lowercase && has_digit {
        Ok(())
    } else {
        let mut error = ValidationError::new("password_complexity");
        error = error.with_message(
            "password must contain uppercase, lowercase and numeric characters".into(),
        );
        Err(error)
    }
}

#[derive(Debug, Deserialize, Validate)]
struct AuthenticateRequest {
    #[validate(length(min = 1, max = 20), regex(path = *USERNAME_REGEX))]
    username: String,

    #[validate(length(min = 16, max = 512), custom(function = "validate_password"))]
    password: String,
}

#[derive(Debug, Serialize)]
struct AuthenticateResponse {
    token: String,
    expires_at: DateTime<Utc>,
    refresh_token: String,
    refresh_token_expires_at: DateTime<Utc>,
}

async fn authenticate(
    State(ctx): State<ApiContext>,
    Auth { .. }: Auth,
    Valid(Json(body)): Valid<Json<AuthenticateRequest>>,
) -> ApiResult<Json<AuthenticateResponse>> {
    let auth_service = ctx.auth_service();
    let Some(user) = auth_service
        .authenticate(&body.username, &body.password)
        .await?
    else {
        return Err(ApiError::Unauthorized);
    };

    let (token, expires_at) = access_token(&ctx, &user)?;
    let (refresh_token, refresh_token_expires_at) =
        auth_service.issue_refresh_token(&user.id).await?;

    Ok(Json(AuthenticateResponse {
        token,
        expires_at,
        refresh_token,
        refresh_token_expires_at,
    }))
}

#[derive(Debug, Deserialize, Validate)]
struct RegisterRequest {
    #[validate(length(max = 30))]
    display_name: Option<String>,

    #[validate(email)]
    email: String,

    #[validate(length(min = 1, max = 20), regex(path = *USERNAME_REGEX))]
    username: String,

    #[validate(length(min = 16, max = 512), custom(function = "validate_password"))]
    password: String,
}

async fn register(
    State(ctx): State<ApiContext>,
    Valid(Json(body)): Valid<Json<RegisterRequest>>,
) -> ApiResult<(StatusCode, Json<User>)> {
    let auth_service = ctx.auth_service();
    let user = auth_service
        .create_user(NewUser {
            display_name: body.display_name,
            username: body.username,
            email: body.email,
            password: body.password,
            role: UserRole::User,
        })
        .await?;

    Ok((StatusCode::CREATED, Json(User::from(user))))
}

#[derive(Debug, Deserialize, Validate)]
struct RefreshTokenRequest {
    #[validate(length(min = 1, max = 256))]
    refresh_token: String,
}

async fn refresh(
    State(ctx): State<ApiContext>,
    Valid(Json(body)): Valid<Json<RefreshTokenRequest>>,
) -> ApiResult<Json<AuthenticateResponse>> {
    let auth_service = ctx.auth_service();
    let Some((user, (refresh_token, refresh_token_expires_at))) = auth_service
        .rotate_refresh_token(&body.refresh_token)
        .await?
    else {
        return Err(ApiError::Unauthorized);
    };

    let (token, expires_at) = access_token(&ctx, &user)?;

    Ok(Json(AuthenticateResponse {
        token,
        expires_at,
        refresh_token,
        refresh_token_expires_at,
    }))
}

async fn logout(
    State(ctx): State<ApiContext>,
    Valid(Json(body)): Valid<Json<RefreshTokenRequest>>,
) -> ApiResult<StatusCode> {
    let auth_service = ctx.auth_service();
    let _ = auth_service
        .revoke_refresh_token(&body.refresh_token)
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

fn access_token(ctx: &ApiContext, user: &UserModel) -> ApiResult<(String, DateTime<Utc>)> {
    let claims = jwt::new_claims(&user.id, user.role);
    let token = jwt::encode(&claims, ctx.jwt_secret.as_bytes())?;
    let expires_at = DateTime::from_timestamp(claims.exp, 0).unwrap();

    Ok((token, expires_at))
}
