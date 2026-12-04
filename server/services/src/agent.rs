//! `/agent/*` → `opencode serve` on loopback, started lazily and restarted if it died.
use crate::{util::quiet, S};
use axum::{
    body::Body,
    extract::{Request, State},
    http::{header, HeaderMap, HeaderName, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::any,
    Json, Router,
};
use futures_util::TryStreamExt;
use hxgo_common::{inside_root, Ctx};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{io::AsyncBufReadExt, sync::Mutex};

pub fn routes() -> Router<S> {
    Router::new().route("/agent/{*rest}", any(proxy))
}

pub struct Agent {
    ctx: Ctx,
    child: Mutex<Option<tokio::process::Child>>,
    http: reqwest::Client,
}

impl Agent {
    pub fn new(ctx: Ctx) -> Self {
        let http = reqwest::Client::builder()
            .no_proxy()
            .connect_timeout(Duration::from_secs(5))
            .build()
            .expect("http client");
        Agent { ctx, child: Mutex::new(None), http }
    }

    fn port(&self) -> u16 {
        self.ctx.cfg.opencode_port
    }

    async fn listening(&self) -> bool {
        tokio::net::TcpStream::connect(("127.0.0.1", self.port())).await.is_ok()
    }

    /// Make sure opencode is up: reuse our child if alive, else (re)spawn and wait for the port.
    async fn ensure(&self) -> anyhow::Result<()> {
        let mut guard = self.child.lock().await;
        if let Some(c) = guard.as_mut() {
            if c.try_wait()?.is_none() {
                return Ok(());
            }
            tracing::warn!("opencode exited; restarting");
            *guard = None;
        }
        if self.listening().await {
            // Something already serves the port (e.g. an opencode left from a previous run).
            return Ok(());
        }
        let exe = find_opencode().ok_or_else(|| anyhow::anyhow!("opencode not found (install it or set HXGO_OPENCODE)"))?;
        let port = self.port().to_string();
        let mut cmd = tokio::process::Command::new(&exe);
        cmd.args(["serve", "--hostname", "127.0.0.1", "--port", &port])
            .current_dir(&self.ctx.cfg.root)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        quiet(&mut cmd);
        let mut child = cmd.spawn().map_err(|e| anyhow::anyhow!("starting {}: {e}", exe.display()))?;
        for pipe in [child.stdout.take().map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>),
                     child.stderr.take().map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>)]
            .into_iter()
            .flatten()
        {
            tokio::spawn(async move {
                let mut lines = tokio::io::BufReader::new(pipe).lines();
                while let Ok(Some(l)) = lines.next_line().await {
                    tracing::info!(target: "opencode", "{l}");
                }
            });
        }
        tracing::info!(exe = %exe.display(), port = self.port(), "opencode starting");
        for _ in 0..150 {
            if self.listening().await {
                *guard = Some(child);
                return Ok(());
            }
            if let Some(st) = child.try_wait()? {
                anyhow::bail!("opencode exited during start ({st})");
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        anyhow::bail!("opencode did not open port {} within 15 s", self.port())
    }
}

/// HXGO_OPENCODE, else `opencode` on PATH (with Windows extensions), else ~/.bun/bin or ~/.opencode/bin.
fn find_opencode() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("HXGO_OPENCODE") {
        return Some(PathBuf::from(p));
    }
    let exts: Vec<String> = if cfg!(windows) {
        vec![".exe".into(), ".cmd".into(), ".bat".into(), String::new()]
    } else {
        vec![String::new()]
    };
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if let Some(h) = home {
        dirs.push(h.join(".bun").join("bin"));
        dirs.push(h.join(".opencode").join("bin"));
    }
    dirs.iter().flat_map(|d| exts.iter().map(move |e| d.join(format!("opencode{e}")))).find(|p| p.is_file())
}

/// Every directory the client names must be the projects root or a project inside it.
fn directory_ok(ctx: &Ctx, uri: &Uri, headers: &HeaderMap) -> Result<(), String> {
    let check = |d: &str| -> Result<(), String> {
        let p = Path::new(d);
        if p.is_absolute() && inside_root(&ctx.cfg.root, p) {
            Ok(())
        } else {
            Err(format!("directory {d:?} is outside the projects folder"))
        }
    };
    if let Some(q) = uri.query() {
        for (k, v) in form_urlencoded_pairs(q) {
            let k = k.to_ascii_lowercase();
            if k == "directory" || k == "location[directory]" || k.ends_with("[directory]") {
                check(&v)?;
            }
        }
    }
    if let Some(v) = headers.get("x-opencode-directory") {
        let d = v.to_str().map_err(|_| "bad x-opencode-directory".to_string())?;
        let d = percent_decode(d);
        check(&d)?;
    }
    Ok(())
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => match (hex(b[i + 1]), hex(b[i + 2])) {
                (Some(h), Some(l)) => {
                    out.push((h * 16 + l) as u8);
                    i += 2;
                }
                _ => out.push(b'%'),
            },
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn form_urlencoded_pairs(q: &str) -> Vec<(String, String)> {
    q.split('&')
        .filter(|kv| !kv.is_empty())
        .map(|kv| {
            let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
            (percent_decode(k), percent_decode(v))
        })
        .collect()
}

const HOP: [&str; 9] =
    ["connection", "keep-alive", "proxy-authenticate", "proxy-authorization", "te", "trailer", "transfer-encoding", "upgrade", "host"];

fn forwardable(name: &HeaderName) -> bool {
    let n = name.as_str();
    !HOP.contains(&n) && !n.starts_with("tailscale-") && !matches!(n, "origin" | "referer" | "cookie" | "x-hxgo" | "x-forwarded-host" | "x-forwarded-for" | "x-forwarded-proto")
}

fn err(code: StatusCode, msg: impl Into<String>) -> Response {
    (code, Json(serde_json::json!({ "error": msg.into() }))).into_response()
}

async fn proxy(State(s): State<S>, req: Request) -> Response {
    let (parts, body) = req.into_parts();
    if let Err(e) = directory_ok(&s.ctx, &parts.uri, &parts.headers) {
        return err(StatusCode::FORBIDDEN, e);
    }
    if let Err(e) = s.agent.ensure().await {
        return err(StatusCode::BAD_GATEWAY, format!("{e:#}"));
    }
    let rest = parts.uri.path().strip_prefix("/agent").unwrap_or("/");
    let url = match parts.uri.query() {
        Some(q) => format!("http://127.0.0.1:{}{rest}?{q}", s.agent.port()),
        None => format!("http://127.0.0.1:{}{rest}", s.agent.port()),
    };
    let mut rb = s.agent.http.request(parts.method.clone(), &url);
    for (k, v) in parts.headers.iter().filter(|(k, _)| forwardable(k)) {
        rb = rb.header(k, v);
    }
    let stream = body.into_data_stream().map_err(std::io::Error::other);
    let resp = match rb.body(reqwest::Body::wrap_stream(stream)).send().await {
        Ok(r) => r,
        Err(e) => return err(StatusCode::BAD_GATEWAY, format!("opencode: {e}")),
    };
    let mut out = Response::builder().status(resp.status().as_u16());
    for (k, v) in resp.headers().iter().filter(|(k, _)| forwardable(k) && *k != header::CONTENT_LENGTH) {
        out = out.header(k, v);
    }
    // SSE and other streams flow through unbuffered.
    out = out.header("x-accel-buffering", "no");
    out.body(Body::from_stream(resp.bytes_stream())).unwrap_or_else(|e| err(StatusCode::BAD_GATEWAY, e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use hxgo_common::Config;

    #[test]
    fn directory_must_be_inside_root() {
        let base = std::env::temp_dir().join(format!("hxgo-agent-{}", std::process::id()));
        std::fs::create_dir_all(base.join("p")).unwrap();
        let root = hxgo_common::canonical(&base).unwrap();
        let ctx = Ctx::new(Config { root: root.clone(), runtime: root.clone(), web: root.clone(), dev: true, opencode_port: 1 });
        let enc = |p: &Path| p.to_string_lossy().replace('/', "%2F").replace(' ', "%20");
        let ok: Uri = format!("/agent/session?directory={}", enc(&root.join("p"))).parse().unwrap();
        assert!(directory_ok(&ctx, &ok, &HeaderMap::new()).is_ok());
        let none: Uri = "/agent/session".parse().unwrap();
        assert!(directory_ok(&ctx, &none, &HeaderMap::new()).is_ok());
        for bad in ["/agent/session?directory=%2F", "/agent/x?location%5Bdirectory%5D=%2Fetc", "/agent/x?directory=p"] {
            let u: Uri = bad.parse().unwrap();
            assert!(directory_ok(&ctx, &u, &HeaderMap::new()).is_err(), "{bad}");
        }
        let mut h = HeaderMap::new();
        h.insert("x-opencode-directory", "%2Ftmp".parse().unwrap());
        assert!(directory_ok(&ctx, &none, &h).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }
}
