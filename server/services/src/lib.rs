//! hxgo services: projects/files/search, git, terminals (pwsh and the opencode TUI over ConPTY),
//! file watcher + `/ws/events`. See PROTOCOL.md sections 2-4.
mod events;
mod files;
mod git;
mod pty;
mod session;
mod state;
mod stats;
pub mod util;

use axum::Router;
use hxgo_common::Ctx;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

pub use util::guard;

/// Router state shared by every service handler.
#[derive(Clone)]
pub struct S {
    pub ctx: Ctx,
    shells: Arc<pty::Shells>,
    ui: Arc<state::UiState>,
    /// project -> its file list (wire paths), dropped when the watcher reports a change there.
    files: Arc<Mutex<HashMap<String, Arc<Vec<String>>>>>,
}

/// Build the services router and start the watcher. Mount it in main.rs and put
/// [`guard`] on the whole app.
pub fn router(ctx: Ctx) -> Router {
    let data = util::data_dir(&ctx);
    tracing::info!(data = %data.display(), "hxgo state folder");
    let shells = Arc::new(pty::Shells::new(ctx.clone(), &data));
    shells.restore_and_persist();
    let s = S {
        shells,
        ui: Arc::new(state::UiState::load(&data)),
        files: Default::default(),
        ctx: ctx.clone(),
    };
    events::start_watcher(ctx);
    events::start_cache_invalidation(s.clone());
    Router::new()
        .merge(files::routes())
        .merge(git::routes())
        .merge(pty::routes())
        .merge(events::routes())
        .merge(state::routes())
        .merge(stats::routes())
        .merge(session::routes())
        // Unknown /api routes answer JSON 404 instead of falling through to the SPA.
        .route("/api/{*rest}", axum::routing::any(|| async { util::not_found("no such api route") }))
        .with_state(s)
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn router_builds_and_unknown_api_is_json_404() {
        use axum::{body::Body, http::Request};
        use tower::ServiceExt;
        let base = std::env::temp_dir().join(format!("hxgo-lib-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        let cfg = hxgo_common::Config { root: base.clone(), runtime: base.join("rt"), web: base.clone(), dev: true, opencode_port: 1 };
        std::env::set_var("HXGO_DATA", base.join("data")); // never touch the real saved terminals
        let app = super::router(hxgo_common::Ctx::new(cfg));
        let r = app.oneshot(Request::get("/api/nope/x").body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(r.status(), 404);
        let _ = std::fs::remove_dir_all(&base);
    }
}
