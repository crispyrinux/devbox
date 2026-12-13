pub mod github;
pub mod handlers;
pub mod model;
pub mod repo;

use axum::routing::{get, patch, post};
use axum::Router;

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(handlers::list_inbox).post(handlers::create_item))
        .route(
            "/{id}",
            patch(handlers::update_inbox_item).delete(handlers::delete_inbox_item),
        )
        .route("/{id}/enrich", post(handlers::refresh_enrichment))
}
