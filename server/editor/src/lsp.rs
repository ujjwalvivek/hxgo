//! A small LSP client: one server process per (server, project root), full-text document sync,
//! diagnostics, completion, hover and go-to-definition.
//!
//! Server commands, args, settings and root markers come from the fork's languages.toml (via the
//! helix-core Loader), so they match what Helix runs. helix-lsp's own Registry is not used: it
//! resolves workspace roots from the process working folder, while hxgo serves many projects
//! from one process.
use helix_core::{syntax::Loader, Language, Rope};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{mpsc, oneshot};

/// Languages hxgo starts servers for (kept small on purpose).
pub const LANGUAGES: &[&str] =
    &["rust", "typescript", "javascript", "tsx", "jsx", "html", "css", "scss", "json", "jsonc", "python", "zig", "markdown", "go"];

/// Extra Python servers (not in languages.toml's python list).
const EXTRA_PYTHON: &[(&str, &str, &[&str])] =
    &[("pyright", "pyright-langserver", &["--stdio"]), ("basedpyright", "basedpyright-langserver", &["--stdio"])];

/// Python servers in the order hxgo prefers them: full language servers first, linters last.
const PYTHON_ORDER: &[&str] = &["pyright", "basedpyright", "pylsp", "jedi", "ty", "zuban", "ruff"];

#[derive(Debug)]
pub enum Event {
    /// Server finished `initialize`: open documents can be synced now.
    Ready,
    Diagnostics { server: String, path: PathBuf, diags: Vec<Value> },
    /// Server process exited.
    Exited { name: String },
}

/// Why a document has no running server (`status.lsp` with state `none` or `error`).
#[derive(Debug, Clone)]
pub struct Fallback {
    pub name: String,
    pub state: &'static str,
    pub detail: String,
}

/// Install command shown when a server is missing.
pub fn install_hint(name: &str) -> &'static str {
    match name {
        "rust-analyzer" => "rustup component add rust-analyzer",
        "tsgo" | "typescript-language-server" => "npm i -g typescript",
        "vscode-html-language-server" | "vscode-css-language-server" | "vscode-json-language-server" => {
            "npm i -g vscode-langservers-extracted"
        }
        "pyright" => "npm i -g pyright",
        "gopls" => "go install golang.org/x/tools/gopls@latest",
        "zls" if cfg!(windows) => "winget install zigtools.zls",
        "zls" => "the zls release from github.com/zigtools/zls (matching your zig)",
        "marksman" if cfg!(windows) => "winget install Artempyanykh.Marksman",
        "marksman" => "the marksman-linux-x64 release from github.com/artempyanykh/marksman",
        _ => "",
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum State {
    Starting,
    Ready,
    Error,
}

pub struct Server {
    pub name: String,
    pub root: PathBuf,
    tx: mpsc::UnboundedSender<String>,
    pending: Mutex<HashMap<i64, oneshot::Sender<Result<Value, String>>>>,
    next_id: AtomicI64,
    caps: OnceLock<Value>,
    /// Methods registered later via client/registerCapability.
    dynamic: Mutex<std::collections::HashSet<String>>,
    pub alive: AtomicBool,
    settings: Option<Value>,
    state: Mutex<(State, String)>,
    /// Active `$/progress` work: (token, title, display text).
    progress: Mutex<Vec<(String, String, String)>>,
    /// Last non-empty stderr line, shown when the server dies.
    stderr_tail: Mutex<String>,
}

impl Server {
    pub fn ready(&self) -> bool {
        self.caps.get().is_some() && self.alive.load(Ordering::Relaxed)
    }

    /// (state, detail, progress) for `status.lsp`.
    pub fn status(&self) -> (State, String, Option<String>) {
        let (st, detail) = self.state.lock().clone();
        let progress = self.progress.lock().last().map(|(_, _, t)| t.clone());
        (st, detail, progress)
    }

    fn fail(&self, why: String) {
        let mut st = self.state.lock();
        if st.0 != State::Error {
            *st = (State::Error, why);
        }
        self.progress.lock().clear();
    }

    pub fn caps(&self) -> &Value {
        static NULL: Value = Value::Null;
        self.caps.get().unwrap_or(&NULL)
    }

    pub fn has(&self, cap: &str) -> bool {
        let method = match cap {
            "completionProvider" => "textDocument/completion",
            "hoverProvider" => "textDocument/hover",
            "definitionProvider" => "textDocument/definition",
            _ => "",
        };
        if self.dynamic.lock().contains(method) {
            return true;
        }
        match self.caps().get(cap) {
            None | Some(Value::Null) | Some(Value::Bool(false)) => false,
            Some(_) => true,
        }
    }

    pub fn notify(&self, method: &str, params: Value) {
        let _ = self.tx.send(json!({"jsonrpc": "2.0", "method": method, "params": params}).to_string());
    }

    pub async fn request(&self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        self.pending.lock().insert(id, tx);
        let msg = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string();
        if self.tx.send(msg).is_err() {
            self.pending.lock().remove(&id);
            return Err(format!("{} is not running", self.name));
        }
        match tokio::time::timeout(Duration::from_secs(15), rx).await {
            Ok(Ok(r)) => r,
            Ok(Err(_)) => Err(format!("{} stopped", self.name)),
            Err(_) => {
                self.pending.lock().remove(&id);
                Err(format!("{} timed out", self.name))
            }
        }
    }

    fn reply(&self, id: Value, result: Value) {
        let _ = self.tx.send(json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string());
    }

    /// Answer `workspace/configuration` from the server's languages.toml settings.
    fn configuration(&self, params: &Value) -> Value {
        let items = params.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
        Value::Array(
            items
                .iter()
                .map(|it| {
                    let Some(settings) = &self.settings else { return Value::Null };
                    match it.get("section").and_then(Value::as_str) {
                        Some(sec) => sec.split('.').try_fold(settings, |v, k| v.get(k)).cloned().unwrap_or(Value::Null),
                        None => settings.clone(),
                    }
                })
                .collect(),
        )
    }
}

fn spawn(
    name: &str,
    cmd: &Path,
    args: &[String],
    env: &HashMap<String, String>,
    settings: Option<Value>,
    root: &Path,
    events: mpsc::UnboundedSender<Event>,
) -> std::io::Result<Arc<Server>> {
    let mut c = tokio::process::Command::new(cmd);
    c.args(args)
        .envs(env)
        .current_dir(root)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let mut child = c.spawn()?;
    let mut stdin = child.stdin.take().expect("piped stdin");
    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    let server = Arc::new(Server {
        name: name.to_string(),
        root: root.to_path_buf(),
        tx,
        pending: Mutex::new(HashMap::new()),
        next_id: AtomicI64::new(1),
        caps: OnceLock::new(),
        dynamic: Mutex::new(Default::default()),
        alive: AtomicBool::new(true),
        settings,
        state: Mutex::new((State::Starting, String::new())),
        progress: Mutex::new(Vec::new()),
        stderr_tail: Mutex::new(String::new()),
    });

    let s = server.clone();
    tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let line = line.trim();
            if !line.is_empty() {
                *s.stderr_tail.lock() = line.chars().take(200).collect();
            }
        }
    });

    tokio::spawn(async move {
        while let Some(body) = rx.recv().await {
            let frame = format!("Content-Length: {}\r\n\r\n{}", body.len(), body);
            if stdin.write_all(frame.as_bytes()).await.is_err() || stdin.flush().await.is_err() {
                break;
            }
        }
    });

    let s = server.clone();
    let ev = events.clone();
    tokio::spawn(async move {
        let mut reader = BufReader::new(stdout);
        loop {
            let Some(body) = read_message(&mut reader).await else { break };
            let Ok(msg) = serde_json::from_slice::<Value>(&body) else { continue };
            handle_incoming(&s, &ev, msg);
        }
        s.alive.store(false, Ordering::Relaxed);
        // Give the stderr reader a moment to catch the last line.
        tokio::time::sleep(Duration::from_millis(100)).await;
        let tail = s.stderr_tail.lock().clone();
        s.fail(if tail.is_empty() { "exited".to_string() } else { format!("exited: {tail}") });
        for (_, p) in s.pending.lock().drain() {
            let _ = p.send(Err(format!("{} exited", s.name)));
        }
        let _ = ev.send(Event::Exited { name: s.name.clone() });
        drop(child);
    });

    let s = server.clone();
    tokio::spawn(async move {
        let root_uri = helix_stdx::Url::from_file_path(&s.root).map(|u| u.to_string()).ok();
        let folder_name = s.root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let params = json!({
            "processId": std::process::id(),
            "clientInfo": {"name": "hxgo"},
            "rootUri": root_uri,
            "rootPath": s.root,
            "workspaceFolders": root_uri.as_ref().map(|u| json!([{"uri": u, "name": folder_name}])),
            "initializationOptions": s.settings,
            "capabilities": {
                "general": {"positionEncodings": ["utf-16"]},
                "workspace": {"configuration": true, "workspaceFolders": true},
                "window": {"workDoneProgress": true},
                "textDocument": {
                    "synchronization": {"didSave": true},
                    "publishDiagnostics": {"relatedInformation": false, "versionSupport": true},
                    "completion": {"dynamicRegistration": true, "completionItem": {"snippetSupport": true, "documentationFormat": ["plaintext"]},
                                   "contextSupport": true},
                    "hover": {"dynamicRegistration": true, "contentFormat": ["markdown", "plaintext"]},
                    "definition": {"linkSupport": true},
                }
            }
        });
        match s.request("initialize", params).await {
            Ok(r) => {
                let _ = s.caps.set(r.get("capabilities").cloned().unwrap_or(json!({})));
                {
                    let mut st = s.state.lock();
                    if st.0 == State::Starting {
                        *st = (State::Ready, String::new());
                    }
                }
                s.notify("initialized", json!({}));
                if let Some(settings) = &s.settings {
                    s.notify("workspace/didChangeConfiguration", json!({"settings": settings}));
                }
                let _ = events.send(Event::Ready);
            }
            Err(e) => {
                tracing::warn!("{}: initialize failed: {e}", s.name);
                s.fail(format!("initialize failed: {e}"));
                s.alive.store(false, Ordering::Relaxed);
            }
        }
    });
    Ok(server)
}

async fn read_message<R: tokio::io::AsyncBufRead + Unpin>(r: &mut R) -> Option<Vec<u8>> {
    let mut len = None;
    loop {
        let mut line = String::new();
        if r.read_line(&mut line).await.ok()? == 0 {
            return None;
        }
        let line = line.trim_end();
        if line.is_empty() {
            if len.is_some() {
                break;
            }
            continue;
        }
        if let Some(v) = line.strip_prefix("Content-Length:") {
            len = v.trim().parse::<usize>().ok();
        }
    }
    let mut body = vec![0; len?];
    r.read_exact(&mut body).await.ok()?;
    Some(body)
}

fn handle_incoming(s: &Server, ev: &mpsc::UnboundedSender<Event>, msg: Value) {
    let method = msg.get("method").and_then(Value::as_str);
    let id = msg.get("id").cloned();
    match (method, id) {
        (None, Some(id)) => {
            let Some(id) = id.as_i64() else { return };
            if let Some(p) = s.pending.lock().remove(&id) {
                let r = match msg.get("error") {
                    Some(e) => Err(e.get("message").and_then(Value::as_str).unwrap_or("error").to_string()),
                    None => Ok(msg.get("result").cloned().unwrap_or(Value::Null)),
                };
                let _ = p.send(r);
            }
        }
        (Some(m), Some(id)) => {
            let params = msg.get("params").cloned().unwrap_or(Value::Null);
            let result = match m {
                "workspace/configuration" => s.configuration(&params),
                "client/registerCapability" => {
                    for r in params.get("registrations").and_then(Value::as_array).into_iter().flatten() {
                        if let Some(m) = r.get("method").and_then(Value::as_str) {
                            s.dynamic.lock().insert(m.to_string());
                        }
                    }
                    Value::Null
                }
                "workspace/workspaceFolders" => {
                    let uri = helix_stdx::Url::from_file_path(&s.root).map(|u| u.to_string()).ok();
                    json!([{"uri": uri, "name": s.root.file_name().map(|n| n.to_string_lossy().into_owned())}])
                }
                _ => Value::Null, // registerCapability, workDoneProgress/create, showMessageRequest…
            };
            s.reply(id, result);
        }
        (Some("$/progress"), None) => {
            let params = msg.get("params").cloned().unwrap_or(Value::Null);
            let token = match params.get("token") {
                Some(Value::String(t)) => t.clone(),
                Some(t) => t.to_string(),
                None => return,
            };
            let v = params.get("value").cloned().unwrap_or(Value::Null);
            let mut list = s.progress.lock();
            match v.get("kind").and_then(Value::as_str) {
                Some("begin") | Some("report") => {
                    let title = v
                        .get("title")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                        .or_else(|| list.iter().find(|e| e.0 == token).map(|e| e.1.clone()))
                        .unwrap_or_default();
                    let text = progress_text(&title, v.get("message").and_then(Value::as_str), v.get("percentage").and_then(Value::as_u64));
                    match list.iter_mut().find(|e| e.0 == token) {
                        Some(e) => e.2 = text,
                        None => list.push((token, title, text)),
                    }
                }
                Some("end") => list.retain(|e| e.0 != token),
                _ => {}
            }
        }
        (Some("textDocument/publishDiagnostics"), None) => {
            let params = msg.get("params").cloned().unwrap_or(Value::Null);
            let uri = params.get("uri").and_then(Value::as_str).unwrap_or("");
            let Ok(url) = uri.parse::<helix_stdx::Url>() else { return };
            let Ok(path) = url.to_file_path() else { return };
            let diags = params.get("diagnostics").and_then(Value::as_array).cloned().unwrap_or_default();
            let _ = ev.send(Event::Diagnostics { server: s.name.clone(), path, diags });
        }
        _ => {}
    }
}

/// "Indexing · 5/120 (core) · 4%" (title, message, percentage; any may be missing).
pub fn progress_text(title: &str, message: Option<&str>, pct: Option<u64>) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !title.is_empty() {
        parts.push(title.to_string());
    }
    if let Some(m) = message.filter(|m| !m.is_empty()) {
        parts.push(m.to_string());
    }
    if let Some(p) = pct {
        parts.push(format!("{p}%"));
    }
    parts.join(" · ")
}

/// Per-document attachment to one server.
pub struct Attach {
    pub server: Arc<Server>,
    pub language_id: String,
    pub opened: bool,
    pub synced_rev: u64,
    pub version: i32,
}

impl Attach {
    /// Bring the server's copy of the document up to date (full-text sync).
    pub fn sync(&mut self, path: &Path, text: &Rope, rev: u64) {
        if !self.server.ready() {
            return;
        }
        let Ok(uri) = helix_stdx::Url::from_file_path(path) else { return };
        if !self.opened {
            self.version = 1;
            self.server.notify(
                "textDocument/didOpen",
                json!({"textDocument": {"uri": uri.to_string(), "languageId": self.language_id,
                                        "version": self.version, "text": text.to_string()}}),
            );
            self.opened = true;
            self.synced_rev = rev;
        } else if self.synced_rev != rev {
            self.version += 1;
            self.server.notify(
                "textDocument/didChange",
                json!({"textDocument": {"uri": uri.to_string(), "version": self.version},
                       "contentChanges": [{"text": text.to_string()}]}),
            );
            self.synced_rev = rev;
        }
    }

    pub fn did_save(&self, path: &Path) {
        if self.opened && self.server.ready() {
            if let Ok(uri) = helix_stdx::Url::from_file_path(path) {
                self.server.notify("textDocument/didSave", json!({"textDocument": {"uri": uri.to_string()}}));
            }
        }
    }

    pub fn did_close(&self, path: &Path) {
        if self.opened && self.server.ready() {
            if let Ok(uri) = helix_stdx::Url::from_file_path(path) {
                self.server.notify("textDocument/didClose", json!({"textDocument": {"uri": uri.to_string()}}));
            }
        }
    }
}

/// Owns the running servers, keyed by (server name, root).
pub struct Manager {
    servers: HashMap<(String, PathBuf), Arc<Server>>,
    /// Commands already found missing, so we only look once.
    missing: HashMap<String, bool>,
    events: mpsc::UnboundedSender<Event>,
}

impl Manager {
    pub fn new(events: mpsc::UnboundedSender<Event>) -> Manager {
        Manager { servers: HashMap::new(), missing: HashMap::new(), events }
    }

    /// Servers for a file: every installed server listed for its language (like Helix), in
    /// preference order; requests go to the first one with the capability. `project` is the
    /// project folder; the root is the topmost folder with a root marker below it.
    pub fn attach(&mut self, loader: &Loader, lang: Language, path: &Path, project: &Path) -> (Vec<Attach>, Option<Fallback>) {
        let cfg = loader.language(lang).config();
        if !LANGUAGES.contains(&cfg.language_id.as_str()) || tokio::runtime::Handle::try_current().is_err() {
            return (Vec::new(), None);
        }
        let mut candidates: Vec<(String, String, Vec<String>, HashMap<String, String>, Option<Value>)> = cfg
            .language_servers
            .iter()
            .filter_map(|f| {
                let c = loader.language_server_configs().get(&f.name)?;
                Some((f.name.clone(), c.command.clone(), c.args.clone(), c.environment.clone(), c.config.clone()))
            })
            .collect();
        if cfg.language_id == "python" {
            for (n, cmd, args) in EXTRA_PYTHON {
                candidates.push((n.to_string(), cmd.to_string(), args.iter().map(|a| a.to_string()).collect(), HashMap::new(), None));
            }
            candidates.sort_by_key(|c| PYTHON_ORDER.iter().position(|n| *n == c.0).unwrap_or(PYTHON_ORDER.len()));
        }
        let mut out = Vec::new();
        if candidates.iter().any(|c| c.0 == "typescript-language-server") && global_tsserver().is_none() {
            // No TypeScript 5/6 around: use TypeScript 7's built-in server (`npm i -g typescript`).
            let local = project.join("node_modules").join("typescript").join("lib").join("tsserver.js");
            if !local.exists() {
                candidates.retain(|c| c.0 != "typescript-language-server");
                candidates.insert(0, ("tsgo".into(), "tsc".into(), vec!["--lsp".into(), "--stdio".into()], HashMap::new(), None));
            }
        }
        let root = find_root(path, project, &cfg.roots);
        let mut fallback = candidates.first().map(|c| Fallback {
            name: c.0.clone(),
            state: "none",
            detail: install_hint(&c.0).to_string(),
        });
        for (name, cmd, args, env, mut settings) in candidates {
            if self.missing.get(&cmd).copied().unwrap_or(false) {
                continue;
            }
            let Some(bin) = find_bin(&cmd) else {
                self.missing.insert(cmd, true);
                continue;
            };
            if name == "typescript-language-server" {
                settings = with_tsserver_path(settings);
            }
            let key = (name.clone(), root.clone());
            let server = match self.servers.get(&key).filter(|s| s.alive.load(Ordering::Relaxed)) {
                Some(s) => s.clone(),
                None => match spawn(&name, &bin, &args, &env, settings, &root, self.events.clone()) {
                    Ok(s) => {
                        tracing::info!("started {name} in {}", root.display());
                        self.servers.insert(key, s.clone());
                        s
                    }
                    Err(e) => {
                        tracing::warn!("starting {name}: {e}");
                        if fallback.as_ref().is_some_and(|f| f.state == "none") {
                            fallback = Some(Fallback { name: name.clone(), state: "error", detail: format!("could not start: {e}") });
                        }
                        continue;
                    }
                },
            };
            let language_id = cfg.language_server_language_id.clone().unwrap_or_else(|| cfg.language_id.clone());
            out.push(Attach { server, language_id, opened: false, synced_rev: 0, version: 0 });
        }
        if !out.is_empty() {
            fallback = None;
        }
        (out, fallback)
    }
}

/// typescript-language-server needs a TypeScript install. When the project has none, point it at
/// the global one (`npm i -g typescript`).
fn with_tsserver_path(settings: Option<Value>) -> Option<Value> {
    let mut s = settings.unwrap_or_else(|| json!({}));
    if s.pointer("/tsserver/path").is_some() {
        return Some(s);
    }
    if let Some(found) = global_tsserver() {
        if let Some(o) = s.as_object_mut() {
            o.insert("tsserver".into(), json!({"path": found}));
        }
    }
    Some(s)
}

/// Full path of a server command. On Windows npm puts three shims in `%APPDATA%\npm`: a bare
/// shell script, a `.ps1` and a `.cmd`; only `.exe`/`.cmd`/`.bat` can be spawned (std runs a `.cmd`
/// through `cmd.exe` with safe quoting), so look for exactly those, in that order, in every PATH dir.
fn find_bin(cmd: &str) -> Option<PathBuf> {
    if !cfg!(windows) {
        return helix_stdx::env::which(cmd).ok();
    }
    let p = Path::new(cmd);
    if p.is_absolute() {
        return p.is_file().then(|| p.to_path_buf());
    }
    let path = std::env::var_os("PATH")?;
    let dirs: Vec<PathBuf> = std::env::split_paths(&path).collect();
    windows_candidates(cmd, dirs.into_iter()).find(|p| p.is_file())
}

fn windows_candidates(cmd: &str, dirs: impl Iterator<Item = PathBuf>) -> impl Iterator<Item = PathBuf> {
    let lower = cmd.to_ascii_lowercase();
    let exts: &[&str] =
        if [".exe", ".cmd", ".bat"].iter().any(|e| lower.ends_with(e)) { &[""] } else { &[".exe", ".cmd", ".bat"] };
    let cmd = cmd.to_string();
    dirs.flat_map(move |d| exts.iter().map(|e| d.join(format!("{cmd}{e}"))).collect::<Vec<_>>())
}

/// tsserver.js of a global TypeScript 5/6 install. TypeScript 7 (the native port) has none;
/// it serves LSP itself via `tsc --lsp --stdio`.
fn global_tsserver() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(tsc) = find_bin("tsc") {
        // unix: bin/tsc -> ../lib/node_modules/typescript/bin/tsc
        if let Ok(real) = std::fs::canonicalize(&tsc) {
            if let Some(pkg) = real.parent().and_then(Path::parent) {
                candidates.push(pkg.join("lib").join("tsserver.js"));
            }
        }
        // windows: %APPDATA%\npm\tsc.cmd -> %APPDATA%\npm\node_modules\typescript
        if let Some(dir) = tsc.parent() {
            candidates.push(dir.join("node_modules").join("typescript").join("lib").join("tsserver.js"));
        }
    }
    candidates.into_iter().find(|p| p.exists())
}

fn find_root(path: &Path, project: &Path, markers: &helix_core::syntax::config::RootMarkers) -> PathBuf {
    let mut top = None;
    for dir in path.ancestors().skip(1) {
        if !dir.starts_with(project) {
            break;
        }
        if std::fs::read_dir(dir).map(|mut d| d.any(|e| e.is_ok_and(|e| markers.is_match(e.file_name())))).unwrap_or(false) {
            top = Some(dir.to_path_buf());
        }
    }
    top.unwrap_or_else(|| project.to_path_buf())
}

// ---------------------------------------------------------------- position helpers (UTF-16)

pub fn to_lsp_pos(text: &Rope, pos: usize) -> Value {
    let line = text.char_to_line(pos);
    let start = text.line_to_char(line);
    let col: usize = text.slice(start..pos).chars().map(char::len_utf16).sum();
    json!({"line": line, "character": col})
}

pub fn from_lsp_pos(text: &Rope, p: &Value) -> Option<usize> {
    let line = p.get("line")?.as_u64()? as usize;
    let col = p.get("character")?.as_u64()? as usize;
    if line >= text.len_lines() {
        return Some(text.len_chars());
    }
    let start = text.line_to_char(line);
    let mut acc = 0;
    for (i, c) in text.line(line).chars().enumerate() {
        if acc >= col || c == '\n' || c == '\r' {
            return Some(start + i);
        }
        acc += c.len_utf16();
    }
    Some(start + text.line(line).len_chars())
}

pub fn from_lsp_range(text: &Rope, r: &Value) -> Option<(usize, usize)> {
    let a = from_lsp_pos(text, r.get("start")?)?;
    let b = from_lsp_pos(text, r.get("end")?)?;
    Some((a.min(b), a.max(b)))
}

pub fn uri_of(path: &Path) -> Option<String> {
    helix_stdx::Url::from_file_path(path).ok().map(|u| u.to_string())
}

/// Same file? Case-insensitive on Windows (servers disagree about drive letter case).
pub fn same_path(a: &Path, b: &Path) -> bool {
    if cfg!(windows) {
        a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
    } else {
        a == b
    }
}

/// Hover contents (MarkupContent | MarkedString | MarkedString[]) as markdown text.
pub fn hover_text(v: &Value) -> String {
    let one = |m: &Value| -> String {
        match m {
            Value::String(s) => s.clone(),
            Value::Object(o) => {
                let val = o.get("value").and_then(Value::as_str).unwrap_or("");
                match o.get("language").and_then(Value::as_str) {
                    Some(lang) => format!("```{lang}\n{val}\n```"),
                    None => val.to_string(),
                }
            }
            _ => String::new(),
        }
    };
    match v.get("contents") {
        Some(Value::Array(a)) => a.iter().map(one).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n"),
        Some(c) => one(c),
        None => String::new(),
    }
}

/// First location of a definition response (Location | Location[] | LocationLink[]).
pub fn first_location(v: &Value) -> Option<(PathBuf, Value)> {
    let loc = match v {
        Value::Array(a) => a.first()?.clone(),
        Value::Object(_) => v.clone(),
        _ => return None,
    };
    let uri = loc.get("uri").or_else(|| loc.get("targetUri"))?.as_str()?;
    let range = loc.get("targetSelectionRange").or_else(|| loc.get("range"))?.clone();
    let path = uri.parse::<helix_stdx::Url>().ok()?.to_file_path().ok()?;
    Some((path, range))
}

/// Strip snippet syntax from an insert text: `${1:name}` -> name, `$0`/`${2}` -> "".
pub fn strip_snippet(s: &str) -> String {
    let re_ph = helix_core::regex::Regex::new(r"\$\{\d+:([^}]*)\}").unwrap();
    let re_tab = helix_core::regex::Regex::new(r"\$\{\d+\}|\$\d+").unwrap();
    let s = re_ph.replace_all(s, "$1");
    re_tab.replace_all(&s, "").into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_text_joins_parts() {
        assert_eq!(progress_text("Indexing", Some("5/120"), Some(4)), "Indexing · 5/120 · 4%");
        assert_eq!(progress_text("Loading", None, None), "Loading");
        assert_eq!(progress_text("", None, Some(40)), "40%");
    }

    #[test]
    fn npm_shims_resolve_to_cmd() {
        let d = std::env::temp_dir().join("hxgo-shim-test");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        for f in ["pyright-langserver", "pyright-langserver.ps1", "pyright-langserver.cmd"] {
            std::fs::write(d.join(f), "").unwrap();
        }
        let found = windows_candidates("pyright-langserver", [d.clone()].into_iter()).find(|p| p.is_file());
        assert_eq!(found, Some(d.join("pyright-langserver.cmd")));
        std::fs::write(d.join("pyright-langserver.exe"), "").unwrap();
        let found = windows_candidates("pyright-langserver", [d.clone()].into_iter()).find(|p| p.is_file());
        assert_eq!(found, Some(d.join("pyright-langserver.exe")));
        let found = windows_candidates("tool.cmd", [d.clone()].into_iter()).collect::<Vec<_>>();
        assert_eq!(found, vec![d.join("tool.cmd")]);
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn helpers() {
        let t = Rope::from("a😀b\nxy\n");
        assert_eq!(to_lsp_pos(&t, 2), json!({"line":0,"character":3}));
        assert_eq!(from_lsp_pos(&t, &json!({"line":0,"character":3})), Some(2));
        assert_eq!(from_lsp_pos(&t, &json!({"line":1,"character":9})), Some(6));
        assert_eq!(strip_snippet("foo(${1:a}, ${2:b})$0"), "foo(a, b)");
        assert_eq!(hover_text(&json!({"contents":{"kind":"markdown","value":"**x**"}})), "**x**");
        assert_eq!(hover_text(&json!({"contents":[{"language":"rust","value":"fn f()"},"doc"]})), "```rust\nfn f()\n```\n\ndoc");
    }
}
