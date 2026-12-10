//! Errors, the request guard, and small helpers shared by the service modules.
use axum::{
    extract::Request,
    http::{header, HeaderMap, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use std::time::{SystemTime, UNIX_EPOCH};

/// JSON error: non-2xx with `{"error":"…"}`.
#[derive(Debug)]
pub struct ApiErr(pub StatusCode, pub String);

pub type ApiResult<T> = Result<T, ApiErr>;

impl IntoResponse for ApiErr {
    fn into_response(self) -> Response {
        (self.0, Json(serde_json::json!({ "error": self.1 }))).into_response()
    }
}
impl From<anyhow::Error> for ApiErr {
    fn from(e: anyhow::Error) -> Self {
        ApiErr(StatusCode::INTERNAL_SERVER_ERROR, format!("{e:#}"))
    }
}
impl From<std::io::Error> for ApiErr {
    fn from(e: std::io::Error) -> Self {
        use std::io::ErrorKind::*;
        let code = match e.kind() {
            NotFound => StatusCode::NOT_FOUND,
            AlreadyExists => StatusCode::CONFLICT,
            PermissionDenied => StatusCode::FORBIDDEN,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiErr(code, e.to_string())
    }
}
pub fn bad(msg: impl Into<String>) -> ApiErr {
    ApiErr(StatusCode::BAD_REQUEST, msg.into())
}
pub fn not_found(msg: impl Into<String>) -> ApiErr {
    ApiErr(StatusCode::NOT_FOUND, msg.into())
}

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Short relative time: now, 5m, 2h, 3d, 2w, 4mo, 1y.
pub fn ago(unix_secs: u64) -> String {
    let now = now_ms() / 1000;
    let d = now.saturating_sub(unix_secs);
    match d {
        0..=59 => "now".into(),
        60..=3599 => format!("{}m", d / 60),
        3600..=86_399 => format!("{}h", d / 3600),
        86_400..=1_209_599 => format!("{}d", d / 86_400),
        1_209_600..=5_183_999 => format!("{}w", d / 604_800),
        5_184_000..=31_535_999 => format!("{}mo", d / 2_592_000),
        _ => format!("{}y", d / 31_536_000),
    }
}

/// Where hxgo keeps its own state (terminal list + scrollback, UI state): `hxgo_common::data_home()`,
/// else `<runtime>/data`.
pub fn data_dir(ctx: &hxgo_common::Ctx) -> std::path::PathBuf {
    let d = hxgo_common::data_home().unwrap_or_else(|| ctx.cfg.runtime.join("data"));
    let _ = std::fs::create_dir_all(&d);
    d
}

// ---------------------------------------------------------------------------------------------
// Request guard
// ---------------------------------------------------------------------------------------------

/// Header the PWA sends on every `/api/*` and `/agent/*` fetch. A cross-site page can only send a
/// custom header after a CORS preflight, which hxgo never grants, so this blocks CSRF.
pub const CSRF_HEADER: &str = "x-hxgo";

fn hostname(authority: &str) -> &str {
    if let Some(rest) = authority.strip_prefix('[') {
        return rest.split(']').next().unwrap_or("");
    }
    authority.rsplit_once(':').map(|(h, _)| h).unwrap_or(authority)
}

/// Hosts we answer to: loopback, the tailnet's MagicDNS names, plus `HXGO_HOSTS` (comma list).
/// Rejecting other Host values defeats DNS rebinding from a browser on this PC.
fn host_allowed(authority: &str) -> bool {
    let h = hostname(authority).to_ascii_lowercase();
    if matches!(h.as_str(), "localhost" | "127.0.0.1" | "::1") || h.ends_with(".ts.net") {
        return true;
    }
    std::env::var("HXGO_HOSTS")
        .map(|v| v.split(',').any(|a| a.trim().eq_ignore_ascii_case(&h)))
        .unwrap_or(false)
}

/// "https://x.ts.net:443" and "x.ts.net" compare equal.
fn same_authority(origin: &str, host: &str) -> bool {
    let o = origin.split_once("://").map(|(_, r)| r).unwrap_or(origin);
    let strip = |s: &str| {
        let s = s.trim_end_matches('/').to_ascii_lowercase();
        s.strip_suffix(":443").or_else(|| s.strip_suffix(":80")).map(str::to_owned).unwrap_or(s)
    };
    strip(o) == strip(host)
}

fn hdr<'a>(h: &'a HeaderMap, k: impl axum::http::header::AsHeaderName) -> Option<&'a str> {
    h.get(k).and_then(|v| v.to_str().ok())
}

/// Check one request; Err is the reason it's refused.
pub fn check(method: &Method, path: &str, h: &HeaderMap) -> Result<(), &'static str> {
    let host = hdr(h, header::HOST).ok_or("no Host")?;
    if !host_allowed(host) {
        return Err("Host not allowed");
    }
    let fwd = hdr(h, "x-forwarded-host");
    if let Some(f) = fwd {
        if !host_allowed(f) {
            return Err("X-Forwarded-Host not allowed");
        }
    }
    if hdr(h, "sec-fetch-site") == Some("cross-site") {
        return Err("cross-site request");
    }
    let is_ws = hdr(h, header::UPGRADE).is_some_and(|u| u.eq_ignore_ascii_case("websocket"));
    match hdr(h, header::ORIGIN) {
        Some(o) => {
            if !(same_authority(o, host) || fwd.is_some_and(|f| same_authority(o, f))) {
                return Err("Origin does not match Host");
            }
        }
        // Browsers always send Origin on WebSocket upgrades; demand it so a page can't hijack one.
        None if is_ws => return Err("WebSocket without Origin"),
        None => {}
    }
    let needs_token = path.starts_with("/api/") || path.starts_with("/agent/");
    if needs_token && method != Method::OPTIONS && hdr(h, CSRF_HEADER) != Some("1") {
        return Err("missing X-Hxgo header");
    }
    Ok(())
}

/// Middleware form of [`check`]. Mount it on the whole app (main.rs) so `/ws/edit` is covered too.
pub async fn guard(req: Request, next: Next) -> Response {
    match check(req.method(), req.uri().path(), req.headers()) {
        Ok(()) => {
            // One phone at a time (see session.rs). Requests without a client id aren't limited.
            let path = req.uri().path().to_string();
            if crate::session::limited(&path) {
                if let Some(c) = crate::session::client_of(req.headers(), req.uri()) {
                    if !crate::session::valid_client(&c) {
                        return (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": "bad client id" }))).into_response();
                    }
                    let take = crate::session::wants_takeover(req.headers(), req.uri());
                    let me = crate::session::short_ua(req.headers());
                    if let crate::session::Verdict::Elsewhere { by, since } = crate::session::get_session().admit(&c, take, &me) {
                        if path.starts_with("/ws/") {
                            use axum::extract::FromRequestParts;
                            let (mut parts, _) = req.into_parts();
                            return match axum::extract::ws::WebSocketUpgrade::from_request_parts(&mut parts, &()).await {
                                Ok(up) => crate::session::busy_ws(up, by, since),
                                Err(e) => e.into_response(),
                            };
                        }
                        return crate::session::busy_http(&by, since);
                    }
                }
            }
            next.run(req).await
        }
        Err(why) => {
            tracing::warn!(path = %req.uri().path(), why, "request refused by guard");
            (StatusCode::FORBIDDEN, Json(serde_json::json!({ "error": why }))).into_response()
        }
    }
}

/// Spawn a background command without flashing a console window on Windows.
pub fn quiet(cmd: &mut tokio::process::Command) -> &mut tokio::process::Command {
    #[cfg(windows)]
    {
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd.kill_on_drop(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn h(pairs: &[(&'static str, &'static str)]) -> HeaderMap {
        let mut m = HeaderMap::new();
        for (k, v) in pairs {
            m.insert(*k, HeaderValue::from_static(v));
        }
        m
    }

    #[test]
    fn guard_rules() {
        let host = ("host", "obsidian.tail1234.ts.net");
        let get = Method::GET;
        // Same-origin API call with the token: ok.
        assert!(check(&get, "/api/tree", &h(&[host, ("origin", "https://obsidian.tail1234.ts.net"), ("x-hxgo", "1")])).is_ok());
        // Missing token.
        assert!(check(&get, "/api/tree", &h(&[host])).is_err());
        // Foreign origin.
        assert!(check(&get, "/api/tree", &h(&[host, ("origin", "https://evil.com"), ("x-hxgo", "1")])).is_err());
        // DNS rebinding: Host is attacker's name.
        assert!(check(&get, "/", &h(&[("host", "evil.com:8787"), ("origin", "http://evil.com:8787")])).is_err());
        // WS needs Origin.
        assert!(check(&get, "/ws/pty", &h(&[host, ("upgrade", "websocket")])).is_err());
        assert!(check(&get, "/ws/pty", &h(&[host, ("upgrade", "websocket"), ("origin", "https://obsidian.tail1234.ts.net")])).is_ok());
        assert!(check(&get, "/ws/pty", &h(&[host, ("upgrade", "websocket"), ("origin", "https://other.tail1234.ts.net")])).is_err());
        // tailscale serve may rewrite Host to the backend and keep the original in X-Forwarded-Host.
        assert!(check(&get, "/ws/edit", &h(&[("host", "127.0.0.1:8787"), ("x-forwarded-host", "obsidian.tail1234.ts.net"), ("upgrade", "websocket"), ("origin", "https://obsidian.tail1234.ts.net")])).is_ok());
        // Local dev.
        assert!(check(&get, "/ws/edit", &h(&[("host", "127.0.0.1:8788"), ("upgrade", "websocket"), ("origin", "http://127.0.0.1:8788")])).is_ok());
        assert!(check(&get, "/api/x", &h(&[host, ("x-hxgo", "1"), ("sec-fetch-site", "cross-site")])).is_err());
        // Static files need no token.
        assert!(check(&get, "/index.html", &h(&[host])).is_ok());
    }

    #[test]
    fn ago_units() {
        let n = now_ms() / 1000;
        assert_eq!(ago(n), "now");
        assert_eq!(ago(n - 7200), "2h");
        assert_eq!(ago(n - 3 * 86_400), "3d");
    }
}

/// A folder given as a wire path: a bare project name ("beta") or a folder inside one
/// ("beta/docs"). safe_path alone wants project/path.
pub fn folder(ctx: &hxgo_common::Ctx, wire: &str, write: bool) -> ApiResult<std::path::PathBuf> {
    let w = wire.trim_matches('/');
    let dir = if !w.contains('/') {
        ctx.project_dir(w).ok_or_else(|| ApiErr(axum::http::StatusCode::NOT_FOUND, format!("no project {w:?}")))?
    } else {
        ctx.safe_path(w, write).map_err(bad)?
    };
    if !dir.is_dir() {
        return Err(bad(format!("{w} is not a folder")));
    }
    Ok(dir)
}
