//! Persistent terminals under ConPTY (portable-pty), keyed by id, reattachable.
//! `kind=pwsh` (default) is a pwsh shell with block marks; `kind=opencode` is the real opencode TUI
//! running in the projects root (the Agent panel).
use crate::{
    util::{bad, ApiErr, ApiResult},
    S,
};
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Query, State,
    },
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use axum::body::Bytes;
use hxgo_common::Ctx;
use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, VecDeque},
    io::{Read, Write},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};
use tokio::sync::broadcast;

/// Output kept per shell for replay on reattach.
const REPLAY: usize = 256 * 1024;
const MAX_SHELLS: usize = 12;
const PROFILE: &str = include_str!("pwsh-marks.ps1");

pub fn routes() -> Router<S> {
    Router::new()
        .route("/ws/pty", get(ws))
        .route("/api/shells", get(list))
        .route("/api/shells/kill", post(kill))
}

#[derive(Clone)]
enum Out {
    Data(Bytes),
    Exit,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Pwsh,
    Opencode,
}

pub struct Shell {
    id: String,
    kind: Kind,
    project: Option<String>,
    title: String,
    alive: AtomicBool,
    writer: Mutex<Box<dyn Write + Send>>,
    master: Mutex<Box<dyn MasterPty + Send>>,
    killer: Mutex<Box<dyn ChildKiller + Send + Sync>>,
    /// Replay buffer and broadcast are updated under this one lock so attach never misses or repeats.
    buf: Mutex<VecDeque<u8>>,
    tx: broadcast::Sender<Out>,
}

pub struct Shells {
    ctx: Ctx,
    map: Mutex<HashMap<String, Arc<Shell>>>,
    profile: PathBuf,
}

impl Shells {
    pub fn new(ctx: Ctx) -> Self {
        // Under the runtime dir (review: not %TEMP%), falling back to temp if that's read-only.
        let mut profile = ctx.cfg.runtime.join("hxgo-profile.ps1");
        if std::fs::create_dir_all(&ctx.cfg.runtime).and_then(|_| std::fs::write(&profile, PROFILE)).is_err() {
            profile = std::env::temp_dir().join("hxgo-profile.ps1");
            if let Err(e) = std::fs::write(&profile, PROFILE) {
                tracing::error!("cannot write pwsh profile: {e}");
            }
        }
        Shells { ctx, map: Mutex::new(HashMap::new()), profile }
    }

    fn get_or_spawn(&self, id: &str, project: Option<String>, kind: Kind) -> anyhow::Result<Arc<Shell>> {
        let mut map = self.map.lock().unwrap();
        if let Some(s) = map.get(id) {
            if s.alive.load(Ordering::SeqCst) {
                return Ok(s.clone());
            }
            map.remove(id);
        }
        map.retain(|_, s| s.alive.load(Ordering::SeqCst));
        if map.len() >= MAX_SHELLS {
            anyhow::bail!("too many shells ({MAX_SHELLS}); close one first");
        }
        let sh = self.spawn(id, project, kind)?;
        map.insert(id.to_string(), sh.clone());
        Ok(sh)
    }

    fn spawn(&self, id: &str, project: Option<String>, kind: Kind) -> anyhow::Result<Arc<Shell>> {
        let (project, cwd) = match kind {
            // opencode always works in the projects root; the user names subfolders in the prompt.
            Kind::Opencode => (None, self.ctx.cfg.root.clone()),
            Kind::Pwsh => {
                let cwd = project.as_deref().and_then(|p| self.ctx.project_dir(p)).unwrap_or_else(|| self.ctx.cfg.root.clone());
                (project, cwd)
            }
        };
        let mut cmd = match kind {
            Kind::Pwsh => {
                let exe = std::env::var("HXGO_SHELL").unwrap_or_else(|_| if cfg!(windows) { "pwsh.exe".into() } else { "pwsh".into() });
                let mut cmd = CommandBuilder::new(&exe);
                if exe.to_ascii_lowercase().contains("pwsh") || exe.to_ascii_lowercase().contains("powershell") {
                    let prof = self.profile.to_string_lossy().replace('\'', "''");
                    cmd.args(["-NoLogo", "-NoExit", "-Command", &format!(". '{prof}'")]);
                }
                cmd
            }
            Kind::Opencode => {
                let exe = find_opencode().ok_or_else(|| anyhow::anyhow!("opencode not found (install it or set HXGO_OPENCODE)"))?;
                let ext = exe.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
                if ext == "cmd" || ext == "bat" {
                    let mut c = CommandBuilder::new("cmd.exe");
                    c.arg("/d");
                    c.arg("/c");
                    c.arg(&exe);
                    c
                } else {
                    CommandBuilder::new(&exe)
                }
            }
        };
        let pty = native_pty_system().openpty(PtySize { rows: 24, cols: 80, pixel_width: 0, pixel_height: 0 })?;
        cmd.cwd(&cwd);
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        cmd.env("HXGO_SHELL_ID", id);
        let mut child = pty.slave.spawn_command(cmd)?;
        drop(pty.slave);
        let killer = child.clone_killer();
        let mut reader = pty.master.try_clone_reader()?;
        let writer = pty.master.take_writer()?;
        let (tx, _) = broadcast::channel(1024);
        let title = match kind {
            Kind::Pwsh => format!("pwsh · {}", project.as_deref().unwrap_or("~")),
            Kind::Opencode => "opencode".to_string(),
        };
        let sh = Arc::new(Shell {
            id: id.to_string(),
            kind,
            project,
            title,
            alive: AtomicBool::new(true),
            writer: Mutex::new(writer),
            master: Mutex::new(pty.master),
            killer: Mutex::new(killer),
            buf: Mutex::new(VecDeque::with_capacity(REPLAY)),
            tx,
        });

        let r = sh.clone();
        std::thread::Builder::new().name(format!("pty-read-{id}")).spawn(move || {
            let mut chunk = [0u8; 16 * 1024];
            loop {
                match reader.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => r.push(&chunk[..n]),
                }
            }
            r.finish();
        })?;
        let w = sh.clone();
        std::thread::Builder::new().name(format!("pty-wait-{id}")).spawn(move || {
            let _ = child.wait();
            w.finish();
        })?;
        tracing::info!(id, ?kind, cwd = %cwd.display(), "terminal started");
        Ok(sh)
    }
}

impl Shell {
    fn push(&self, data: &[u8]) {
        let mut buf = self.buf.lock().unwrap();
        buf.extend(data);
        if buf.len() > REPLAY {
            let extra = buf.len() - REPLAY;
            buf.drain(..extra);
            // Start replay on a line boundary when one is near, so it doesn't open mid-escape.
            if let Some(nl) = buf.iter().take(4096).position(|&b| b == b'\n') {
                buf.drain(..=nl);
            }
        }
        let _ = self.tx.send(Out::Data(Bytes::copy_from_slice(data)));
    }

    fn finish(&self) {
        if self.alive.swap(false, Ordering::SeqCst) {
            let _buf = self.buf.lock().unwrap();
            let _ = self.tx.send(Out::Exit);
            tracing::info!(id = %self.id, "shell exited");
        }
    }

    fn attach(&self) -> (Vec<u8>, broadcast::Receiver<Out>) {
        let buf = self.buf.lock().unwrap();
        let rx = self.tx.subscribe();
        let (a, b) = buf.as_slices();
        ([a, b].concat(), rx)
    }

    fn write(&self, data: &[u8]) {
        let mut w = self.writer.lock().unwrap();
        let _ = w.write_all(data).and_then(|_| w.flush());
    }

    fn resize(&self, cols: u16, rows: u16) {
        let size = PtySize { rows: rows.clamp(2, 500), cols: cols.clamp(10, 1000), pixel_width: 0, pixel_height: 0 };
        let _ = self.master.lock().unwrap().resize(size);
    }

    fn kill(&self) {
        let _ = self.killer.lock().unwrap().kill();
        self.finish();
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

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 32 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

#[derive(Deserialize)]
struct PtyQ {
    id: String,
    project: Option<String>,
    kind: Option<String>,
}

async fn ws(State(s): State<S>, Query(q): Query<PtyQ>, up: WebSocketUpgrade) -> Response {
    if !valid_id(&q.id) {
        return bad("shell id: 1-32 of [A-Za-z0-9_-]").into_response();
    }
    let kind = match q.kind.as_deref() {
        None | Some("") | Some("pwsh") => Kind::Pwsh,
        Some("opencode") => Kind::Opencode,
        Some(k) => return bad(format!("unknown terminal kind {k:?} (pwsh | opencode)")).into_response(),
    };
    let project = q.project.filter(|p| !p.is_empty());
    if let Some(p) = &project {
        if s.ctx.project_dir(p).is_none() {
            return ApiErr(StatusCode::NOT_FOUND, format!("no project {p:?}")).into_response();
        }
    }
    let shells = s.shells.clone();
    let id = q.id.clone();
    let sh = match tokio::task::spawn_blocking(move || shells.get_or_spawn(&id, project, kind)).await {
        Ok(Ok(sh)) => sh,
        Ok(Err(e)) => return ApiErr(StatusCode::SERVICE_UNAVAILABLE, format!("{e:#}")).into_response(),
        Err(e) => return ApiErr(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };
    up.max_message_size(1 << 20).on_upgrade(move |sock| pump(sh, sock))
}

#[derive(Deserialize)]
struct ClientMsg {
    i: Option<String>,
    r: Option<(u16, u16)>,
}

/// Output goes out as binary frames (raw bytes; xterm takes Uint8Array), so multibyte
/// characters split across reads are never mangled.
async fn pump(sh: Arc<Shell>, mut sock: WebSocket) {
    let (replay, mut rx) = sh.attach();
    if !replay.is_empty() && sock.send(Message::Binary(replay.into())).await.is_err() {
        return;
    }
    if !sh.alive.load(Ordering::SeqCst) {
        let _ = sock.send(Message::Binary(Bytes::from_static(b"\r\n[process exited]\r\n"))).await;
        return;
    }
    // After a resize PSReadLine redraws the prompt and can swallow a key typed during the redraw
    // (seen when a phone wakes, reattaches and types at once). Hold input briefly after a resize.
    let mut hold: Option<tokio::time::Instant> = None;
    let mut held: Vec<u8> = Vec::new();
    loop {
        let release = async {
            match hold {
                Some(t) => tokio::time::sleep_until(t).await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            _ = release => {
                hold = None;
                if !held.is_empty() { sh.write(&std::mem::take(&mut held)); }
            }
            out = rx.recv() => match out {
                Ok(Out::Data(b)) => if sock.send(Message::Binary(b)).await.is_err() { break },
                Ok(Out::Exit) | Err(broadcast::error::RecvError::Closed) => {
                    let _ = sock.send(Message::Binary(Bytes::from_static(b"\r\n[process exited]\r\n"))).await;
                    let _ = sock.send(Message::Close(None)).await;
                    break;
                }
                Err(broadcast::error::RecvError::Lagged(n)) => {
                    tracing::warn!(id = %sh.id, n, "slow pty client skipped output");
                }
            },
            m = sock.recv() => {
                let mut input: Option<Vec<u8>> = None;
                match m {
                    Some(Ok(Message::Text(t))) => {
                        if let Ok(c) = serde_json::from_str::<ClientMsg>(t.as_str()) {
                            if let Some((cols, rows)) = c.r {
                                sh.resize(cols, rows);
                                hold = Some(tokio::time::Instant::now() + std::time::Duration::from_millis(250));
                            }
                            input = c.i.map(String::into_bytes);
                        }
                    }
                    Some(Ok(Message::Binary(b))) => input = Some(b.to_vec()),
                    Some(Ok(_)) => {}
                    None | Some(Err(_)) => break,
                }
                if let Some(i) = input {
                    if hold.is_some() { held.extend(i) } else { sh.write(&i) }
                }
            }
        }
    }
    if !held.is_empty() {
        sh.write(&held);
    }
}

async fn list(State(s): State<S>) -> Json<Value> {
    let map = s.shells.map.lock().unwrap();
    let mut v: Vec<Value> = map
        .values()
        .map(|sh| json!({ "id": sh.id, "kind": if sh.kind == Kind::Opencode { "opencode" } else { "pwsh" }, "project": sh.project, "title": sh.title, "alive": sh.alive.load(Ordering::SeqCst) }))
        .collect();
    v.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    Json(Value::Array(v))
}

#[derive(Deserialize)]
struct KillB {
    id: String,
}

async fn kill(State(s): State<S>, Json(b): Json<KillB>) -> ApiResult<Json<Value>> {
    let sh = s.shells.map.lock().unwrap().remove(&b.id);
    match sh {
        Some(sh) => {
            sh.kill();
            Ok(Json(json!({ "ok": true })))
        }
        None => Err(ApiErr(StatusCode::NOT_FOUND, format!("no shell {}", b.id))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hxgo_common::Config;

    #[test]
    fn shell_roundtrip_and_reattach() {
        let base = std::env::temp_dir().join(format!("hxgo-pty-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        if cfg!(unix) {
            std::env::set_var("HXGO_SHELL", "sh");
        }
        let ctx = Ctx::new(Config { root: base.clone(), runtime: base.join("rt"), web: base.clone(), dev: true, opencode_port: 1 });
        let shells = Shells::new(ctx);
        assert!(shells.profile.exists());
        let sh = shells.get_or_spawn("t1", None, Kind::Pwsh).unwrap();
        sh.write("echo hx\u{e9}go-ok\n".as_bytes());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let (replay, _) = sh.attach();
            if String::from_utf8_lossy(&replay).contains("hx\u{e9}go-ok\r\n") || String::from_utf8_lossy(&replay).contains("hx\u{e9}go-ok\n") {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "no output: {:?}", String::from_utf8_lossy(&replay));
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        // Same id reattaches to the same process.
        assert!(Arc::ptr_eq(&sh, &shells.get_or_spawn("t1", None, Kind::Pwsh).unwrap()));
        sh.kill();
        assert!(!sh.alive.load(Ordering::SeqCst));
        let _ = std::fs::remove_dir_all(&base);
    }
}
