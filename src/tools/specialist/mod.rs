use axum::routing::{get, post};
use axum::Router;

use crate::state::AppState;

pub mod evm;
pub mod glb;
pub mod handlers;
pub mod markdown_qa;
pub mod ocr;

pub fn json_router() -> Router<AppState> {
    Router::new()
        .route("/capabilities", get(handlers::capabilities_handler))
        .route("/evm/units", post(handlers::evm_units_handler))
        .route("/evm/address", post(handlers::evm_address_handler))
        .route("/evm/keccak", post(handlers::evm_keccak_handler))
        .route("/evm/calldata", post(handlers::evm_calldata_handler))
        .route("/markdown-qa", post(handlers::markdown_qa_handler))
}

pub fn upload_router() -> Router<AppState> {
    Router::new()
        .route("/glb/inspect", post(handlers::glb_inspect_handler))
        .route("/ocr", post(handlers::ocr_handler))
}
