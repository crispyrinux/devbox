use axum::routing::{get, post};
use axum::Router;

use crate::state::AppState;

pub mod handlers;
pub mod markitdown;
pub mod md_to_pdf;
pub mod pdf_to_docx;

pub fn json_router() -> Router<AppState> {
    Router::new()
        .route("/capabilities", get(handlers::get_capabilities))
        .route("/md-to-pdf/preview", post(handlers::preview_md_to_pdf))
        .route("/md-to-pdf", post(handlers::md_to_pdf))
        .route(
            "/markitdown/download/{batch_id}",
            get(handlers::download_markitdown_output),
        )
        .route(
            "/jobs/{job_id}/report",
            get(handlers::get_job_validation_report),
        )
}

pub fn upload_router() -> Router<AppState> {
    Router::new()
        .route("/pdf-to-docx", post(handlers::pdf_to_docx))
        .route("/docx-to-pdf", post(handlers::docx_to_pdf))
        .route("/markitdown", post(handlers::convert_markitdown_batch))
}
