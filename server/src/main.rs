//! hxgo: phone-only code server. One exe: editor engine, services, static PWA.
use axum::{
    extract::{Request, State},
    http::{header, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use hxgo_common::{Config, Ctx};
use std::{net::SocketAddr, path::PathBuf};
#[cfg(feature = "embed")]
mod embed;

use tower_http::{
    compression::CompressionLayer,
    services::{ServeDir, ServeFile},
    set_header::SetResponseHeaderLayer,
};

fn env_path(key: &str, default: PathBuf) -> PathBuf {
    std::env::var_os(key).map(PathBuf::from).unwrap_or(default)
}

fn config() -> Config {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let root = env_path("HXGO_ROOT", home.join(".devlogs"));
    let _ = std::fs::create_dir_all(&root);
    let root = dunce(root);
    Config {
        root,
        runtime: dunce(runtime_dir()),
        web: env_path("HXGO_WEB", PathBuf::from("web/dist")),
        dev: std::env::var("HXGO_DEV").map(|v| v == "1").unwrap_or(false),
        opencode_port: std::env::var("HXGO_OPENCODE_PORT").ok().and_then(|v| v.parse().ok()).unwrap_or(4096),
    }
}

/// HXGO_RUNTIME, else the runtime built into a release exe, else ./server/runtime (repo checkout).
fn runtime_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("HXGO_RUNTIME") {
        return PathBuf::from(p);
    }
    #[cfg(feature = "embed")]
    if let Some(p) = embed::runtime() {
        return p;
    }
    PathBuf::from("server/runtime")
}

/// Canonicalize without the \\?\ prefix Windows adds.
fn dunce(p: PathBuf) -> PathBuf {
    hxgo_common::canonical(&p).unwrap_or(p)
}

/// Tailscale serve proxies from the tailnet to 127.0.0.1 and adds identity headers.
/// We only listen on loopback, and require the header so a local process can't
/// impersonate the phone by accident. HXGO_ALLOW restricts to specific logins.
async fn auth(State(ctx): State<Ctx>, req: Request, next: Next) -> Response {
    if ctx.cfg.dev {
        return next.run(req).await;
    }
    let login = req.headers().get("tailscale-user-login").and_then(|v| v.to_str().ok()).map(str::to_owned);
    match login {
        Some(l) => {
            if let Ok(allow) = std::env::var("HXGO_ALLOW") {
                if !allow.split(',').any(|a| a.trim().eq_ignore_ascii_case(&l)) {
                    return (StatusCode::FORBIDDEN, "not allowed").into_response();
                }
            }
            next.run(req).await
        }
        None => (StatusCode::UNAUTHORIZED, "open hxgo through tailscale serve").into_response(),
    }
}

async fn whoami(req: Request) -> impl IntoResponse {
    let h = |k: &str| req.headers().get(k).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    Json(serde_json::json!({ "login": h("tailscale-user-login"), "name": h("tailscale-user-name") }))
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .with_writer(|| hxgo_common::serverlog::Tee)
        .init();
    let cfg = config();
    tracing::info!(root = %cfg.root.display(), runtime = %cfg.runtime.display(), dev = cfg.dev, "hxgo config");
    let ctx = Ctx::new(cfg.clone());

    let app = Router::new()
        .route("/api/whoami", get(whoami))
        .merge(hxgo_editor::router(ctx.clone()))
        .merge(hxgo_services::router(ctx.clone()));
    // The web app: HXGO_WEB on disk if set (dev), else the copy built into a release exe.
    let on_disk = std::env::var_os("HXGO_WEB").is_some() || cfg!(not(feature = "embed"));
    let app = if on_disk {
        let index = cfg.web.join("index.html");
        app.fallback_service(ServeDir::new(&cfg.web).fallback(ServeFile::new(&index)))
    } else {
        #[cfg(feature = "embed")]
        let app = app.fallback(embed::web);
        app
    };
    let app = app
        .layer(SetResponseHeaderLayer::if_not_present(header::CACHE_CONTROL, HeaderValue::from_static("no-cache")))
        .layer(CompressionLayer::new())
        .layer(middleware::from_fn_with_state(ctx.clone(), auth))
        // Outermost: Host/Origin/X-Hxgo checks, so no other web page can drive hxgo through the
        // phone's browser (cross-site WebSocket hijacking, CSRF, DNS rebinding). Invisible to the user.
        .layer(middleware::from_fn(hxgo_services::guard));

    let port: u16 = std::env::var("HXGO_PORT").ok().and_then(|v| v.parse().ok()).unwrap_or(8787);
    if cfg.dev && port == 8787 {
        anyhow::bail!("HXGO_DEV=1 skips the Tailscale check; it must not run on 8787, which tailscale serve exposes. Use HXGO_PORT=8788.");
    }
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let l = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("hxgo on http://{addr}");
    axum::serve(l, app).await?;
    Ok(())
}
