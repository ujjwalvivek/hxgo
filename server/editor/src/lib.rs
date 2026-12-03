//! hxgo editor engine: helix-core documents + the /ws/edit viewport protocol (see PROTOCOL.md).
use axum::Router;
use hxgo_common::Ctx;

pub fn router(_ctx: Ctx) -> Router {
    Router::new()
}
