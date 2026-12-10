//! Persistent terminals under ConPTY (portable-pty), keyed by id, reattachable.
//! `kind=pwsh` (default) is the shell with block marks: fish on Linux, pwsh on Windows (the wire
//! name stays `pwsh`). `kind=opencode` and `kind=claude` are the real agent TUIs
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
use hxgo_common::{inside_root, Ctx};
use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};
use serde::{Deserialize, Serialize};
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
const REPLAY: usize = 1024 * 1024;
const MAX_SHELLS: usize = 12;
#[cfg(windows)]
const PROFILE: &str = include_str!("pwsh-marks.ps1");
#[cfg(windows)]
const PROFILE_NAME: &str = "hxgo-profile.ps1";
#[cfg(not(windows))]
const PROFILE: &str = include_str!("fish-marks.fish");
#[cfg(not(windows))]
const PROFILE_NAME: &str = "hxgo-profile.fish";
/// Back to the main screen with mouse reporting, bracketed paste and hidden cursor undone.
const RESET_MODES: &[u8] = b"\x1b[?1049l\x1b[?1047l\x1b[?47l\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1004l\x1b[?1006l\x1b[?1015l\x1b[?2004l\x1b[?1l\x1b[?25h";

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
    Claude,
}

impl Kind {
    /// An agent's full-screen TUI rather than the shell.
    fn tui(self) -> bool {
        self != Kind::Pwsh
    }
    fn name(self) -> &'static str {
        match self {
            Kind::Pwsh => "pwsh",
            Kind::Opencode => "opencode",
            Kind::Claude => "claude",
        }
    }
    fn parse(s: &str) -> Option<Kind> {
        match s {
            "" | "pwsh" => Some(Kind::Pwsh),
            "opencode" => Some(Kind::Opencode),
            "claude" => Some(Kind::Claude),
            _ => None,
        }
    }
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
    /// Last directory the shell reported (OSC 7), so a restart reopens it there.
    cwd: Mutex<PathBuf>,
    /// Last window title the program set (OSC 0 / 2): claude's conversation summary, opencode's
    /// session, fish's folder or command. The phone's session lists show it.
    name: Mutex<String>,
    /// Output arrived since the scrollback was last saved to disk.
    dirty: AtomicBool,
    /// A client attached before: its terminal answered the queries in the replay buffer.
    attached: AtomicBool,
    /// Private modes (alt screen, mouse, bracketed paste…) the program has set, so a TUI can be
    /// reattached without replaying its whole output history.
    modes: Mutex<Modes>,
}

/// Tracks DEC private modes (`CSI ? Pn h` / `CSI ? Pn l`) across output chunks.
#[derive(Default)]
struct Modes {
    st: u8, // 0 text, 1 after ESC, 2 in CSI ?, 3 in other CSI
    num: u32,
    nums: Vec<u32>,
    set: std::collections::BTreeMap<u32, bool>,
}

impl Modes {
    /// Modes worth restoring on a fresh terminal: cursor keys, cursor visibility, alt screens,
    /// mouse reporting and encodings, focus events, bracketed paste.
    const KEEP: [u32; 12] = [1, 25, 47, 1047, 1049, 1000, 1002, 1003, 1004, 1006, 1015, 2004];

    fn feed(&mut self, data: &[u8]) {
        for &b in data {
            match self.st {
                0 => if b == 0x1b { self.st = 1 },
                1 => {
                    self.st = if b == b'[' { 3 } else if b == 0x1b { 1 } else { 0 };
                    self.num = 0;
                    self.nums.clear();
                }
                2 | 3 => match b {
                    b'?' if self.st == 3 && self.num == 0 && self.nums.is_empty() => self.st = 2,
                    b'0'..=b'9' => self.num = self.num.saturating_mul(10).saturating_add((b - b'0') as u32),
                    b';' => self.nums.push(std::mem::take(&mut self.num)),
                    0x1b => self.st = 1,
                    0x40..=0x7e => {
                        if self.st == 2 && (b == b'h' || b == b'l') {
                            self.nums.push(self.num);
                            for &n in &self.nums {
                                if Self::KEEP.contains(&n) {
                                    self.set.insert(n, b == b'h');
                                }
                            }
                        }
                        self.st = 0;
                    }
                    0x20..=0x3f => {}
                    _ => self.st = 0,
                },
                _ => self.st = 0,
            }
        }
    }

    /// Escape sequences that put a blank terminal into the same modes, screen cleared.
    fn restore(&self) -> Vec<u8> {
        let mut out = b"\x1b[0m".to_vec();
        let alt = [1049u32, 1047, 47];
        for n in alt.iter().chain(Self::KEEP.iter().filter(|n| !alt.contains(n))) {
            if let Some(&on) = self.set.get(n) {
                out.extend_from_slice(format!("\x1b[?{n}{}", if on { 'h' } else { 'l' }).as_bytes());
            }
        }
        out.extend_from_slice(b"\x1b[H\x1b[2J");
        out
    }
}

/// What's saved so terminals come back after hxgo restarts (`<data>/terminals.json`).
#[derive(Serialize, Deserialize, PartialEq, Clone, Debug)]
struct Saved {
    id: String,
    kind: String,
    project: Option<String>,
    cwd: PathBuf,
}

pub struct Shells {
    ctx: Ctx,
    map: Mutex<HashMap<String, Arc<Shell>>>,
    profile: PathBuf,
    /// `<data>/terminals`: terminals.json plus one `<id>.log` scrollback file per terminal.
    dir: PathBuf,
    last_saved: Mutex<Vec<Saved>>,
}

impl Shells {
    pub fn new(ctx: Ctx, data: &std::path::Path) -> Self {
        // Under the runtime dir (review: not %TEMP%), falling back to temp if that's read-only.
        let mut profile = ctx.cfg.runtime.join(PROFILE_NAME);
        if std::fs::create_dir_all(&ctx.cfg.runtime).and_then(|_| std::fs::write(&profile, PROFILE)).is_err() {
            profile = std::env::temp_dir().join(PROFILE_NAME);
            if let Err(e) = std::fs::write(&profile, PROFILE) {
                tracing::error!("cannot write the shell profile: {e}");
            }
        }
        let dir = data.join("terminals");
        let _ = std::fs::create_dir_all(&dir);
        Shells { ctx, map: Mutex::new(HashMap::new()), profile, dir, last_saved: Mutex::new(Vec::new()) }
    }

    /// Bring back the terminals that were open when hxgo last stopped: same id, kind and folder,
    /// with their old scrollback shown above a "restarted" line. Then keep saving every 2 s.
    pub fn restore_and_persist(self: &Arc<Self>) {
        let list: Vec<Saved> = std::fs::read(self.dir.join("terminals.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        for t in list {
            if !valid_id(&t.id) {
                continue;
            }
            let kind = Kind::parse(&t.kind).unwrap_or(Kind::Pwsh);
            let cwd = (t.cwd.is_dir() && inside_root(&self.ctx.cfg.root, &t.cwd)).then_some(t.cwd.clone());
            // A TUI's old output is only a pile of screen redraws: an agent starts clean.
            let mut old = if kind.tui() { Vec::new() } else { std::fs::read(self.dir.join(format!("{}.log", t.id))).unwrap_or_default() };
            if !old.is_empty() {
                // leave whatever screen and modes the old output ended in before the marker
                old.extend_from_slice(RESET_MODES);
                old.extend_from_slice(b"\x1b[0m\r\n\x1b[2m--- hxgo restarted ---\x1b[0m\r\n");
            }
            match self.spawn(&t.id, t.project.clone(), kind, cwd, old) {
                Ok(sh) => {
                    self.map.lock().unwrap().insert(t.id.clone(), sh);
                }
                Err(e) => tracing::warn!(id = %t.id, "could not restore terminal: {e:#}"),
            }
        }
        let me = self.clone();
        let _ = std::thread::Builder::new().name("pty-persist".into()).spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_secs(2));
            me.persist();
        });
    }

    /// Save dirty scrollback and the list of live terminals; forget terminals whose process ended.
    fn persist(&self) {
        let shells: Vec<Arc<Shell>> = {
            let mut map = self.map.lock().unwrap();
            let dead: Vec<String> = map.iter().filter(|(_, s)| !s.alive.load(Ordering::SeqCst)).map(|(k, _)| k.clone()).collect();
            for id in dead {
                map.remove(&id);
                let _ = std::fs::remove_file(self.dir.join(format!("{id}.log")));
            }
            map.values().cloned().collect()
        };
        for sh in &shells {
            if sh.dirty.swap(false, Ordering::SeqCst) && sh.kind == Kind::Pwsh {
                let (data, _) = sh.attach(false);
                let _ = write_atomic(&self.dir.join(format!("{}.log", sh.id)), &data);
            }
        }
        let mut list: Vec<Saved> = shells
            .iter()
            .map(|s| Saved {
                id: s.id.clone(),
                kind: s.kind.name().into(),
                project: s.project.clone(),
                cwd: s.cwd.lock().unwrap().clone(),
            })
            .collect();
        list.sort_by(|a, b| a.id.cmp(&b.id));
        let mut last = self.last_saved.lock().unwrap();
        if *last != list {
            if let Ok(b) = serde_json::to_vec_pretty(&list) {
                if write_atomic(&self.dir.join("terminals.json"), &b).is_ok() {
                    *last = list;
                }
            }
        }
    }

    fn forget(&self, id: &str) {
        self.map.lock().unwrap().remove(id);
        let _ = std::fs::remove_file(self.dir.join(format!("{id}.log")));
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
        let sh = self.spawn(id, project, kind, None, Vec::new())?;
        map.insert(id.to_string(), sh.clone());
        Ok(sh)
    }

    fn spawn(&self, id: &str, project: Option<String>, kind: Kind, cwd_at: Option<PathBuf>, preload: Vec<u8>) -> anyhow::Result<Arc<Shell>> {
        let (project, cwd) = match kind {
            // opencode always works in the projects root; the user names subfolders in the prompt.
            Kind::Opencode | Kind::Claude => (None, self.ctx.cfg.root.clone()),
            Kind::Pwsh => {
                let cwd = cwd_at
                    .or_else(|| project.as_deref().and_then(|p| self.ctx.project_dir(p)))
                    .unwrap_or_else(|| self.ctx.cfg.root.clone());
                (project, cwd)
            }
        };
        let mut cmd = match kind {
            Kind::Pwsh => {
                let exe = std::env::var("HXGO_SHELL").unwrap_or_else(|_| if cfg!(windows) { "pwsh.exe".into() } else { "fish".into() });
                let mut cmd = CommandBuilder::new(&exe);
                let lower = exe.to_ascii_lowercase();
                if lower.contains("pwsh") || lower.contains("powershell") {
                    let prof = self.profile.to_string_lossy().replace('\'', "''");
                    cmd.args(["-NoLogo", "-NoExit", "-Command", &format!(". '{prof}'")]);
                } else if lower.ends_with("fish") {
                    let prof = self.profile.to_string_lossy().replace('\'', "\\'");
                    cmd.args(["-i", "-C", &format!("source '{prof}'")]);
                }
                cmd
            }
            Kind::Opencode | Kind::Claude => {
                let name = kind.name();
                let exe = find_agent(name).ok_or_else(|| anyhow::anyhow!("{name} not found (install it or set HXGO_{})", name.to_ascii_uppercase()))?;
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
            Kind::Pwsh => format!("{} · {}", shell_name(), project.as_deref().unwrap_or("~")),
            _ => kind.name().to_string(),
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
            // scrollback from before a restart: its queries were answered long ago
            buf: Mutex::new(VecDeque::from(strip_queries(&preload))),
            tx,
            cwd: Mutex::new(cwd.clone()),
            name: Mutex::new(String::new()),
            dirty: AtomicBool::new(true),
            attached: AtomicBool::new(false),
            modes: Mutex::new(Modes::default()),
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
        self.modes.lock().unwrap().feed(data);
        if buf.len() > REPLAY {
            let extra = buf.len() - REPLAY;
            buf.drain(..extra);
            // Start replay on a line boundary when one is near, so it doesn't open mid-escape.
            if let Some(nl) = buf.iter().take(4096).position(|&b| b == b'\n') {
                buf.drain(..=nl);
            }
        }
        let _ = self.tx.send(Out::Data(Bytes::copy_from_slice(data)));
        drop(buf);
        self.dirty.store(true, Ordering::SeqCst);
        if let Some(dir) = osc7_dir(data) {
            *self.cwd.lock().unwrap() = dir;
        }
        if let Some(t) = osc_title(data) {
            *self.name.lock().unwrap() = t;
        }
    }

    fn finish(&self) {
        if self.alive.swap(false, Ordering::SeqCst) {
            let _buf = self.buf.lock().unwrap();
            let _ = self.tx.send(Out::Exit);
            tracing::info!(id = %self.id, "shell exited");
        }
    }

    /// Replay buffer and a live receiver. `client`: a terminal is attaching (not a save).
    fn attach(&self, client: bool) -> (Vec<u8>, broadcast::Receiver<Out>) {
        let buf = self.buf.lock().unwrap();
        let rx = self.tx.subscribe();
        let (a, b) = buf.as_slices();
        let data = [a, b].concat();
        // The first client must see ConPTY's startup cursor query (it waits for the answer);
        // later ones would answer it again.
        if client && self.attached.swap(true, Ordering::SeqCst) {
            // A TUI is reattached as a blank screen in its current modes; the client's resize then
            // makes it redraw (see `pump`). Replaying megabytes of old redraws garbled the screen.
            if self.kind.tui() {
                return (self.modes.lock().unwrap().restore(), rx);
            }
            (strip_queries(&data), rx)
        } else {
            (data, rx)
        }
    }

    /// Whether `attach(true)` would hand a reattaching TUI a blank screen it must redraw.
    fn redraws_on_attach(&self) -> bool {
        self.kind.tui() && self.attached.load(Ordering::SeqCst)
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

/// The last `ESC ] 7 ; file://host/path` (current directory) in a chunk, if it names a folder.
/// The last window title in `data` (OSC 0 or 2), cleaned: leading status glyphs (claude's spinner,
/// ✳ and the like) and spaces go. None when there is none, or it's empty after that.
fn osc_title(data: &[u8]) -> Option<String> {
    let start = [b"\x1b]0;".as_slice(), b"\x1b]2;".as_slice()]
        .iter()
        .filter_map(|m| data.windows(m.len()).rposition(|w| w == *m).map(|i| i + m.len()))
        .max()?;
    let rest = &data[start..];
    let end = rest.iter().position(|&b| b == 0x1b || b == 0x07)?;
    let t = String::from_utf8_lossy(&rest[..end]);
    let t = t.trim_start_matches(|c: char| !c.is_alphanumeric() && c != '/' && c != '~' && c != '.').trim();
    (!t.is_empty()).then(|| t.chars().take(80).collect())
}

fn osc7_dir(data: &[u8]) -> Option<PathBuf> {
    const MARK: &[u8] = b"\x1b]7;file://";
    let start = data.windows(MARK.len()).rposition(|w| w == MARK)? + MARK.len();
    let rest = &data[start..];
    let end = rest.iter().position(|&b| b == 0x1b || b == 0x07)?;
    let url = std::str::from_utf8(&rest[..end]).ok()?;
    let path = &url[url.find('/')?..]; // skip the host part
    let mut bytes = Vec::new();
    let pb = path.as_bytes();
    let mut i = 0;
    while i < pb.len() {
        if pb[i] == b'%' && i + 2 < pb.len() {
            if let Ok(v) = u8::from_str_radix(std::str::from_utf8(&pb[i + 1..i + 3]).ok()?, 16) {
                bytes.push(v);
                i += 3;
                continue;
            }
        }
        bytes.push(pb[i]);
        i += 1;
    }
    let mut p = String::from_utf8(bytes).ok()?;
    // file:///C:/x -> C:/x on Windows
    if p.len() > 2 && p.as_bytes()[0] == b'/' && p.as_bytes()[2] == b':' {
        p.remove(0);
    }
    let p = PathBuf::from(p);
    p.is_dir().then_some(p)
}

fn write_atomic(path: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path)
}

/// The shell's name for terminal titles: fish, pwsh, bash...
fn shell_name() -> String {
    let exe = std::env::var("HXGO_SHELL").unwrap_or_else(|_| if cfg!(windows) { "pwsh".into() } else { "fish".into() });
    let base = exe.rsplit(['/', '\\']).next().unwrap_or(&exe).to_string();
    base.strip_suffix(".exe").map(str::to_string).unwrap_or(base)
}

/// An agent program (opencode, claude): HXGO_<NAME>, else on PATH (with Windows extensions),
/// else ~/.local/bin, ~/.bun/bin or ~/.opencode/bin.
fn find_agent(name: &str) -> Option<PathBuf> {
    if let Some(p) = std::env::var_os(format!("HXGO_{}", name.to_ascii_uppercase())) {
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
        dirs.push(h.join(".local").join("bin"));
        dirs.push(h.join(".bun").join("bin"));
        dirs.push(h.join(".opencode").join("bin"));
    }
    dirs.iter().flat_map(|d| exts.iter().map(move |e| d.join(format!("{name}{e}")))).find(|p| p.is_file())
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

async fn ws(State(s): State<S>, Query(q): Query<PtyQ>, h: axum::http::HeaderMap, uri: axum::http::Uri, up: WebSocketUpgrade) -> Response {
    let client = crate::session::client_of(&h, &uri);
    if !valid_id(&q.id) {
        return bad("shell id: 1-32 of [A-Za-z0-9_-]").into_response();
    }
    let kind = match Kind::parse(q.kind.as_deref().unwrap_or("")) {
        Some(k) => k,
        None => return bad(format!("unknown terminal kind {:?} (pwsh | opencode | claude)", q.kind.unwrap_or_default())).into_response(),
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
    up.max_message_size(1 << 20).on_upgrade(move |sock| async move {
        let sess = crate::session::get_session();
        if let Some(c) = &client {
            sess.socket_opened(c);
        }
        pump(sh, sock, client.clone()).await;
        if let Some(c) = &client {
            sess.socket_closed(c);
        }
    })
}

#[derive(Deserialize)]
struct ClientMsg {
    i: Option<String>,
    r: Option<(u16, u16)>,
    /// The client lost track of a TUI's screen: send it a blank screen and make the TUI repaint.
    #[serde(default)]
    redraw: bool,
}

/// Output goes out as binary frames (raw bytes; xterm takes Uint8Array), so multibyte
/// characters split across reads are never mangled.
async fn pump(sh: Arc<Shell>, mut sock: WebSocket, client: Option<String>) {
    // A reattached TUI gets a blank screen; nudge its size once the client says how big it is,
    // so it repaints everything (a resize to the same size is a no-op for ConPTY).
    let mut jiggle = sh.redraws_on_attach();
    let mut settle: Option<(u16, u16)> = None;
    let mut size: Option<(u16, u16)> = None;
    let (replay, mut rx) = sh.attach(true);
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
    let evicted = async move {
        match client {
            Some(c) => crate::session::evicted(&c).await,
            None => std::future::pending().await,
        }
    };
    tokio::pin!(evicted);
    loop {
        let release = async {
            match hold {
                Some(t) => tokio::time::sleep_until(t).await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            by = &mut evicted => {
                crate::session::send_evicted(&mut sock, &by).await;
                break;
            }
            _ = release => {
                hold = None;
                if let Some((cols, rows)) = settle.take() { sh.resize(cols, rows); }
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
                                size = Some((cols, rows));
                                if std::mem::take(&mut jiggle) {
                                    sh.resize(cols, rows.saturating_sub(1).max(2));
                                    settle = Some((cols, rows));
                                } else if settle.is_some() {
                                    settle = Some((cols, rows));
                                } else {
                                    sh.resize(cols, rows);
                                }
                                hold = Some(tokio::time::Instant::now() + std::time::Duration::from_millis(250));
                            }
                            if c.redraw && sh.kind.tui() && settle.is_none() {
                                if let Some((cols, rows)) = size {
                                    let blank = sh.modes.lock().unwrap().restore();
                                    if sock.send(Message::Binary(blank.into())).await.is_err() { break }
                                    sh.resize(cols, rows.saturating_sub(1).max(2));
                                    settle = Some((cols, rows));
                                    hold = Some(tokio::time::Instant::now() + std::time::Duration::from_millis(120));
                                }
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

/// Terminal queries (cursor position, device attributes, status) in replayed output would be
/// answered a second time by a reattaching terminal, and the stray reply eats the first key
/// typed next. Stripped from every replay but the first.
fn strip_queries(data: &[u8]) -> Vec<u8> {
    const Q: [&[u8]; 6] = [b"\x1b[6n", b"\x1b[5n", b"\x1b[c", b"\x1b[0c", b"\x1b[>c", b"\x1b[>0c"];
    let mut out = Vec::with_capacity(data.len());
    let mut i = 0;
    while i < data.len() {
        if data[i] == 0x1b {
            if let Some(q) = Q.iter().find(|q| data[i..].starts_with(q)) {
                i += q.len();
                continue;
            }
        }
        out.push(data[i]);
        i += 1;
    }
    out
}

async fn list(State(s): State<S>) -> Json<Value> {
    let map = s.shells.map.lock().unwrap();
    let mut v: Vec<Value> = map
        .values()
        .map(|sh| json!({ "id": sh.id, "kind": sh.kind.name(), "project": sh.project, "title": sh.title, "name": sh.name.lock().unwrap().clone(), "alive": sh.alive.load(Ordering::SeqCst) }))
        .collect();
    v.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    Json(Value::Array(v))
}

#[derive(Deserialize)]
struct KillB {
    id: String,
}

async fn kill(State(s): State<S>, Json(b): Json<KillB>) -> ApiResult<Json<Value>> {
    let sh = s.shells.map.lock().unwrap().get(&b.id).cloned();
    match sh {
        Some(sh) => {
            sh.kill();
            s.shells.forget(&b.id);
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
    fn titles() {
        assert_eq!(osc_title(b"x\x1b]0;\xe2\x9c\xb3 Fix the parser\x07y").as_deref(), Some("Fix the parser"));
        assert_eq!(osc_title(b"\x1b]2;one\x1b\\ \x1b]0;two\x07").as_deref(), Some("two"));
        assert_eq!(osc_title(b"\x1b]0;~/code\x07").as_deref(), Some("~/code"));
        assert_eq!(osc_title(b"\x1b]0; \x07"), None);
        assert_eq!(osc_title(b"no title"), None);
    }

    #[test]
    fn osc7_cwd() {
        let tmp = std::env::temp_dir();
        let url = format!("x\x1b]7;file://host{}\x1b\\y", tmp.to_string_lossy().replace(' ', "%20"));
        assert_eq!(osc7_dir(url.as_bytes()), Some(tmp.clone()));
        assert_eq!(osc7_dir(b"\x1b]7;file:///nope/not/here\x07"), None);
        assert_eq!(osc7_dir(b"plain output"), None);
    }

    #[test]
    fn modes_tracked_across_chunks() {
        let mut m = Modes::default();
        m.feed(b"hi\x1b[?1049h\x1b[?10");
        m.feed(b"00;1006h\x1b[?25l\x1b[1;1Hx\x1b[?1000l");
        assert_eq!(m.set.get(&1049), Some(&true));
        assert_eq!(m.set.get(&1006), Some(&true));
        assert_eq!(m.set.get(&1000), Some(&false));
        assert_eq!(m.set.get(&25), Some(&false));
        let r = String::from_utf8(m.restore()).unwrap();
        assert!(r.starts_with("\x1b[0m\x1b[?1049h"), "{r:?}");
        assert!(r.contains("\x1b[?1006h") && r.contains("\x1b[?1000l") && r.ends_with("\x1b[H\x1b[2J"));
    }

    #[test]
    fn replay_drops_terminal_queries() {
        assert_eq!(super::strip_queries(b"a\x1b[6nb\x1b[cc\x1b[1;1Hd"), b"abc\x1b[1;1Hd".to_vec());
    }

    #[test]
    fn shell_roundtrip_and_reattach() {
        let base = std::env::temp_dir().join(format!("hxgo-pty-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        if cfg!(unix) {
            std::env::set_var("HXGO_SHELL", "sh");
        }
        let ctx = Ctx::new(Config { root: base.clone(), runtime: base.join("rt"), web: base.clone(), dev: true, opencode_port: 1 });
        let shells = Arc::new(Shells::new(ctx, &base.join("data")));
        assert!(shells.profile.exists());
        let sh = shells.get_or_spawn("t1", None, Kind::Pwsh).unwrap();
        sh.write("echo hx\u{e9}go-ok\n".as_bytes());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let (replay, _) = sh.attach(false);
            if String::from_utf8_lossy(&replay).contains("hx\u{e9}go-ok\r\n") || String::from_utf8_lossy(&replay).contains("hx\u{e9}go-ok\n") {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "no output: {:?}", String::from_utf8_lossy(&replay));
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        // Same id reattaches to the same process.
        assert!(Arc::ptr_eq(&sh, &shells.get_or_spawn("t1", None, Kind::Pwsh).unwrap()));
        // Persisting writes the list and scrollback; a new Shells restores the terminal with it.
        shells.persist();
        assert!(base.join("data/terminals/terminals.json").exists());
        assert!(std::fs::read(base.join("data/terminals/t1.log")).unwrap().len() > 0);
        let ctx2 = Ctx::new(Config { root: base.clone(), runtime: base.join("rt"), web: base.clone(), dev: true, opencode_port: 1 });
        let shells2 = Arc::new(Shells::new(ctx2, &base.join("data")));
        shells2.restore_and_persist();
        let back = shells2.map.lock().unwrap().get("t1").cloned().expect("restored");
        let (replay, _) = back.attach(false);
        assert!(String::from_utf8_lossy(&replay).contains("hxgo restarted"));
        back.kill();
        sh.kill();
        assert!(!sh.alive.load(Ordering::SeqCst));
        let _ = std::fs::remove_dir_all(&base);
    }
}
