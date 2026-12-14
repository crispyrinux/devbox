use axum::routing::post;
use axum::Router;

use crate::state::AppState;

pub mod certs;
pub mod handlers;
pub mod keys;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/inspect", post(handlers::inspect_cert_handler))
        .route("/self-signed", post(handlers::self_signed_cert_handler))
        .route("/keypair", post(handlers::generate_keypair_handler))
}
