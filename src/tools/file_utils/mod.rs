use axum::routing::{get, post};
use axum::Router;

use crate::state::AppState;

pub mod disk_usage;
pub mod duplicates;
pub mod guard;
pub mod handlers;
pub mod rename;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/duplicates/scan", post(handlers::scan_duplicates_handler))
        .route(
            "/duplicates/trash",
            post(handlers::trash_duplicates_handler),
        )
        .route("/rename/preview", post(handlers::rename_preview_handler))
        .route("/rename/apply", post(handlers::rename_apply_handler))
        .route("/rename/undo", post(handlers::rename_undo_handler))
        .route("/rename/history", get(handlers::rename_history_handler))
        .route("/disk-usage", post(handlers::disk_usage_handler))
}
