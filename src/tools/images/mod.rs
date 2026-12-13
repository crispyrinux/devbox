use axum::routing::{get, post};
use axum::Router;

use crate::state::AppState;

pub mod handlers;
pub mod process;

pub fn json_router() -> Router<AppState> {
    Router::new().route("/download/{batch_id}", get(handlers::download_batch))
}

pub fn upload_router() -> Router<AppState> {
    Router::new().route("/process", post(handlers::process_images))
}
