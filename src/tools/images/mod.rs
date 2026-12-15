use axum::routing::{get, post};
use axum::Router;

use crate::state::AppState;

pub mod handlers;
pub mod pixel_code;
pub mod preprocess;
pub mod process;
pub mod svg_ai;
pub mod upscale;
pub mod vectorize;

pub fn json_router() -> Router<AppState> {
    Router::new()
        .route("/capabilities", get(handlers::capabilities_handler))
        .route("/download/{batch_id}", get(handlers::download_batch))
        .route(
            "/preprocess/download/{id}",
            get(handlers::download_preprocess_png),
        )
        .route(
            "/vectorize/download/{id}",
            get(handlers::download_vectorize_svg),
        )
        .route(
            "/vectorize/refine-ai",
            post(handlers::refine_svg_ai_handler),
        )
}

pub fn upload_router() -> Router<AppState> {
    Router::new()
        .route("/process", post(handlers::process_images))
        .route("/preprocess", post(handlers::preprocess_image_handler))
        .route("/upscale", post(handlers::upscale_image_handler))
        .route("/vectorize", post(handlers::vectorize_image_handler))
        .route("/pixel-code", post(handlers::pixel_code_handler))
}
