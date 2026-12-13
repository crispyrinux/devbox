pub mod generate;
pub mod handlers;
pub mod scan;

use axum::routing::post;
use axum::Router;

use crate::state::AppState;

pub fn json_router() -> Router<AppState> {
    Router::new().route("/generate", post(handlers::generate_qr_handler))
}

pub fn upload_router() -> Router<AppState> {
    Router::new().route("/scan", post(handlers::scan_qr_handler))
}
