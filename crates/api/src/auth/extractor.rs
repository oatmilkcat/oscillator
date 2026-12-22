use axum::{
    extract::FromRequestParts,
    http::{header, request::Parts},
};

use domain::user::models::{Action, Permission, Resource, UserId, UserRole};

use crate::{auth::jwt, context::ApiContext, errors};

#[derive(Debug, Clone)]
pub struct Auth {
    pub user_id: Option<UserId>,
    pub role: Option<UserRole>,
}

impl Auth {
    pub fn is_authenticated(&self) -> bool {
        self.user_id.is_some()
    }

    pub fn user_id(&self) -> Result<&UserId, errors::ApiError> {
        self.user_id.as_ref().ok_or(errors::ApiError::Unauthorized)
    }
}

impl FromRequestParts<ApiContext> for Auth {
    type Rejection = errors::ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &ApiContext,
    ) -> Result<Self, Self::Rejection> {
        let auth_header = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok());
        let maybe_claims = jwt::decode_bearer(auth_header, state.jwt_secret.as_bytes())?;

        let Some(claims) = maybe_claims else {
            return Ok(Self {
                user_id: None,
                role: None,
            });
        };

        Ok(Self {
            user_id: Some(claims.sub),
            role: Some(claims.role),
        })
    }
}

impl<A: Action, R: Resource> FromRequestParts<ApiContext> for Permission<A, R> {
    type Rejection = errors::ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &ApiContext,
    ) -> Result<Self, Self::Rejection> {
        let auth_header = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok());
        let maybe_claims = jwt::decode_bearer(auth_header, state.jwt_secret.as_bytes())?;

        let Some(claims) = maybe_claims else {
            return Err(errors::ApiError::Unauthorized);
        };

        if !Self::can(claims.role) {
            return Err(errors::ApiError::Forbidden);
        }

        Ok(Self::new())
    }
}
