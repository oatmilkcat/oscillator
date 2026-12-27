use axum::Router;
use tower_http::trace::TraceLayer;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use api::{ApiResult, context::ApiContext, docs::ApiDoc, errors::ApiError, handlers};
use common::{Config, logging};

#[tokio::main]
async fn main() {
    logging::init_tracing("api=trace,tower_http=trace");

    let config = match Config::from_env() {
        Ok(config) => config,
        Err(err) => {
            tracing::error!(%err, "failed to load configuration");
            std::process::exit(1);
        }
    };

    let state = ApiContext {
        db: db::connection::get_connection(&config.database_url).await,
        jwt_secret: config.jwt_secret,
    };

    db::run_migrations(&state.db).await.unwrap();

    let app = Router::<ApiContext>::new()
        .nest("/auth", handlers::auth::router())
        .nest("/users", handlers::users::router())
        .nest("/albums", handlers::albums::router())
        .nest("/artists", handlers::artists::router())
        .with_state(state.clone())
        .merge(SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", ApiDoc::openapi()))
        .layer(TraceLayer::new_for_http())
        .fallback(|| async { Err(ApiError::NotFound) as ApiResult<()> });

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
