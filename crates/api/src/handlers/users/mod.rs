use axum::Router;

use crate::context::ApiContext;

pub fn router() -> Router<ApiContext> {
    Router::new()
}
