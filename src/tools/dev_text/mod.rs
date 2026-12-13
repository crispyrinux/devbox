pub mod diff;
pub mod handlers;
pub mod jq;
pub mod regex_tool;
pub mod sql;
pub mod structured;
pub mod time_cron;

use axum::routing::post;
use axum::Router;

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/structured", post(handlers::structured_handler))
        .route("/jq", post(handlers::jq_handler))
        .route("/sql", post(handlers::sql_handler))
        .route("/regex", post(handlers::regex_handler))
        .route("/diff", post(handlers::diff_handler))
        .route("/time", post(handlers::time_handler))
        .route("/cron", post(handlers::cron_handler))
}
