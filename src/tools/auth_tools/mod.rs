pub mod handlers;
pub mod jwt;
pub mod password_hash;

use axum::routing::post;
use axum::Router;

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/jwt/inspect", post(handlers::inspect_jwt_handler))
        .route("/password/hash", post(handlers::hash_password_handler))
        .route("/password/verify", post(handlers::verify_password_handler))
}
