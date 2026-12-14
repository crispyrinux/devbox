use axum::routing::{get, post};
use axum::Router;

use crate::state::AppState;

pub mod handlers;
pub mod ops;

pub fn json_router() -> Router<AppState> {
    Router::new().route("/download/{id}", get(handlers::download_handler))
}

pub fn upload_router() -> Router<AppState> {
    Router::new()
        .route("/inspect", post(handlers::inspect_handler))
        .route("/merge", post(handlers::merge_handler))
        .route("/split", post(handlers::split_handler))
        .route("/rotate", post(handlers::rotate_handler))
        .route("/watermark", post(handlers::watermark_handler))
        .route("/compress", post(handlers::compress_handler))
        .route("/organize", post(handlers::organize_handler))
}
