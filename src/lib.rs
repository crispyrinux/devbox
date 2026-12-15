pub mod ai;
pub mod cli;
pub mod config;
pub mod db;
pub mod embedded_ui;
pub mod error;
pub mod jobs;
pub mod logs;
pub mod secrets;
pub mod state;
pub mod system;
pub mod temp_manager;
pub mod tools;
pub mod upload;

use std::time::Instant;

use axum::body::Body;
use axum::extract::DefaultBodyLimit;
use axum::http::Request;
use axum::middleware::{self, Next};
use axum::response::Response;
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
    let api_router = Router::new()
        .merge(json_api)
        .merge(upload_api)
        .layer(middleware::from_fn(log_api_activity));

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

async fn log_api_activity(req: Request<Body>, next: Next) -> Response {
    let method = req.method().clone();
    let path = req.uri().path().to_string();
    let is_log_poll = (path.starts_with("/system/logs") || path.starts_with("/api/system/logs"))
        && method == axum::http::Method::GET;

    let started = Instant::now();
    let response = next.run(req).await;
    if is_log_poll {
        return response;
    }

    let status = response.status().as_u16();
    let latency_ms = started.elapsed().as_millis();
    if status >= 500 {
        tracing::error!(method = %method, path = %path, status, latency_ms, "API request failed");
    } else if status >= 400 {
        tracing::warn!(method = %method, path = %path, status, latency_ms, "API request rejected");
    } else {
        tracing::info!(method = %method, path = %path, status, latency_ms, "API request");
    }

    response
}
