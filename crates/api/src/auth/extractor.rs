use axum::{
    extract::FromRequestParts,
    http::{StatusCode, header},
};

use crate::context::ApiContext;
use crate::errors;

#[derive(Debug, Clone, Copy)]
pub struct Auth {
    pub is_authenticated: bool,
}

impl FromRequestParts<ApiContext> for Auth {
    type Rejection = errors::ApiError;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        state: &ApiContext,
    ) -> Result<Self, Self::Rejection> {
        let auth_header = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok());

        if auth_header != None {
            Err(errors::ApiError::Unauthorized)
        } else {
            Ok(Self {
                is_authenticated: true,
            })
        }
    }
}
