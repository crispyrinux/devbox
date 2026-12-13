use axum::routing::{get, post};
use axum::Router;

use crate::state::AppState;

pub mod ffmpeg;
pub mod handlers;
pub mod youtube;

pub fn json_router() -> Router<AppState> {
    Router::new()
        .route("/capabilities", get(handlers::get_capabilities))
        .route("/youtube/info", post(handlers::youtube_info))
        .route("/youtube/download", post(handlers::youtube_download))
}

pub fn upload_router() -> Router<AppState> {
    Router::new()
        .route("/trim", post(handlers::ffmpeg_trim))
        .route("/extract-audio", post(handlers::ffmpeg_extract_audio))
        .route("/to-gif", post(handlers::ffmpeg_to_gif))
        .route("/compress", post(handlers::ffmpeg_compress))
        .route("/sequence-to-mp4", post(handlers::ffmpeg_sequence_to_mp4))
}
