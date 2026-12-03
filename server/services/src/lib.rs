//! hxgo services: projects/files/search, git, terminals (pwsh over ConPTY), opencode proxy.
use axum::Router;
use hxgo_common::Ctx;

pub fn router(_ctx: Ctx) -> Router {
    Router::new()
}
