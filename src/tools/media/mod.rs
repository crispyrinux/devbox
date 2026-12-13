use axum::routing::{get, post};
use axum::Router;

use crate::state::AppState;

pub mod handlers;
pub mod youtube;

pub fn json_router() -> Router<AppState> {
    Router::new()
        .route("/capabilities", get(handlers::get_capabilities))
        .route("/youtube/info", post(handlers::youtube_info))
        .route("/youtube/download", post(handlers::youtube_download))
}
