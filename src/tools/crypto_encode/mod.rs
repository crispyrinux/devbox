pub mod encoding;
pub mod handlers;
pub mod hash;
pub mod ids;

use axum::routing::post;
use axum::Router;

use crate::state::AppState;

pub fn json_router() -> Router<AppState> {
    Router::new()
        .route("/hash", post(handlers::hash_text))
        .route("/encode", post(handlers::transform_encoding))
        .route("/ids", post(handlers::create_ids))
}

pub fn upload_router() -> Router<AppState> {
    Router::new().route("/hash/file", post(handlers::hash_file))
}
