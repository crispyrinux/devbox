pub mod ai;
pub mod cli;
pub mod config;
pub mod db;
pub mod embedded_ui;
pub mod error;
pub mod jobs;
pub mod secrets;
pub mod state;
pub mod system;
pub mod temp_manager;
pub mod tools;
pub mod upload;

use axum::extract::DefaultBodyLimit;
use axum::Router;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;

use crate::state::AppState;

const MAX_JSON_BODY_BYTES: usize = 2 * 1024 * 1024;
const MAX_UPLOAD_BODY_BYTES: usize = 1024 * 1024 * 1024;

pub fn build_router(state: AppState) -> Router {
    let json_api = Router::new()
        .merge(system::routes::router())
        .merge(jobs::routes::router())
        .merge(ai::routes::router())
        .merge(tools::json_router())
        .layer(RequestBodyLimitLayer::new(MAX_JSON_BODY_BYTES));

    let upload_api = tools::upload_router().layer(DefaultBodyLimit::max(MAX_UPLOAD_BODY_BYTES));
    let api_router = Router::new().merge(json_api).merge(upload_api);

    let app = Router::new().nest("/api", api_router);
    let app = match state.config.static_dir.as_ref() {
        Some(static_dir) if static_dir.join("index.html").is_file() => {
            let index_html = static_dir.join("index.html");
            app.fallback_service(ServeDir::new(static_dir).fallback(ServeFile::new(index_html)))
        }
        _ => app.fallback(embedded_ui::serve_embedded_ui),
    };

    app.layer(TraceLayer::new_for_http()).with_state(state)
}
