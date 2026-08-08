use axum::{
    Router,
    middleware::{from_extractor, from_extractor_with_state},
    routing::get,
};
use tower_http::trace::TraceLayer;
use tracing_subscriber::EnvFilter;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use api::{
    ApiResult, auth::extractor::Auth, context::ApiContext, docs::ApiDoc, errors::ApiError, handlers,
};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .or_else(|_| EnvFilter::try_new("api=trace,tower_http=trace"))
                .unwrap(),
        )
        .init();

    let state = ApiContext {
        db: db::connection::get_connection(&std::env::var("DATABASE_URL").unwrap()).await,
    };

    let app = Router::<ApiContext>::new()
        .nest("/auth", handlers::auth::router())
        .nest("/users", handlers::users::router())
        .nest("/albums", handlers::albums::router())
        .route_layer(from_extractor_with_state::<Auth, _>(state.clone()))
        .with_state(state.clone())
        .merge(SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", ApiDoc::openapi()))
        .layer(TraceLayer::new_for_http())
        .fallback(|| async { Err(ApiError::NotFound) as ApiResult<()> });

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
