use axum::routing::{get, post};
use axum::Router;

use crate::state::AppState;

pub mod handlers;
pub mod lan_drop;
pub mod ports;

pub fn json_router() -> Router<AppState> {
    Router::new()
        .route("/ports", get(handlers::list_ports))
        .route("/ports/{pid}/kill", post(handlers::kill_port_process))
        .route("/lan-drop/status", get(handlers::lan_drop_status))
        .route("/lan-drop/start", post(handlers::start_lan_drop))
        .route("/lan-drop/stop", post(handlers::stop_lan_drop))
        .route(
            "/lan-drop/files/{file_id}",
            get(handlers::download_lan_drop_file).delete(handlers::delete_lan_drop_file),
        )
}

pub fn upload_router() -> Router<AppState> {
    Router::new().route("/lan-drop/files", post(handlers::upload_pc_files))
}
