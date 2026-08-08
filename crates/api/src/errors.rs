use axum::{Json, http::StatusCode, response::IntoResponse};
use domain::DbError;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("authentication required")]
    Unauthorized,

    #[error("user forbidden from performing this action")]
    Forbidden,

    #[error("request path invalid/not found")]
    NotFound,

    #[error("entity not found")]
    EntityNotFound,

    #[error("internal server error; contact support if this keeps happening")]
    InternalServerError,
}

pub type ErrorIdentifier = str;

impl ApiError {
    fn status_code(&self) -> StatusCode {
        match self {
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::Forbidden => StatusCode::FORBIDDEN,
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::EntityNotFound => StatusCode::NOT_FOUND,
            Self::InternalServerError => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    fn identifier(&self) -> &'static ErrorIdentifier {
        match self {
            Self::Unauthorized => "unauthorized",
            Self::Forbidden => "forbidden",
            Self::NotFound => "request_path_invalid",
            Self::EntityNotFound => "entity_not_found",
            Self::InternalServerError => "internal_server_error",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
struct ApiErrorResponse {
    error: ApiErrorDescription,
}

#[derive(Debug, Clone, Serialize)]
struct ApiErrorDescription {
    identifier: &'static ErrorIdentifier,
    message: Option<String>,
}

impl From<ApiError> for ApiErrorResponse {
    fn from(value: ApiError) -> Self {
        Self {
            error: ApiErrorDescription {
                identifier: value.identifier(),
                message: Some(value.to_string()),
            },
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> axum::response::Response {
        (self.status_code(), Json(ApiErrorResponse::from(self))).into_response()
    }
}

impl From<DbError> for ApiError {
    fn from(_value: DbError) -> Self {
        Self::InternalServerError
    }
}
