//! hxgo editor engine: helix-core documents + the /ws/edit viewport protocol (see PROTOCOL.md).
pub mod engine;
pub mod frame;
pub mod gitdiff;
pub mod lang;
pub mod lsp;
pub mod preview;
pub mod session;
pub mod unwrap_md;

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    response::Response,
    routing::get,
    Router,
};
use engine::{Editor, Level, Outcome};
use futures_util::{SinkExt, StreamExt};
use hxgo_common::{Ctx, Event};
use parking_lot::Mutex;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast;

/// What every connection should push: a frame (rendered per connection, with its own ack)
/// or a ready JSON message.
#[derive(Clone, Debug)]
enum Push {
    Frame,
    Json(Arc<String>),
}

pub struct Shared {
    ctx: Ctx,
    ed: Mutex<Editor>,
    /// Last applied input/key seq per client id (survives reconnects).
    acks: Mutex<HashMap<String, u64>>,
    tx: broadcast::Sender<Push>,
    /// Last session JSON written to disk (skip identical writes).
    last_saved: Mutex<String>,
    /// Language server events, taken by the background task.
    lsp_rx: Mutex<Option<tokio::sync::mpsc::UnboundedReceiver<lsp::Event>>>,
}

#[derive(Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
enum In {
    Hello { rows: usize, cols: Option<usize>, client: Option<String>, last_seq: Option<u64> },
    Resize { rows: usize, cols: Option<usize> },
    Open { path: String, line: Option<usize> },
    Cmd { name: String, count: Option<usize> },
    Input { seq: Option<u64>, text: String },
    Key { seq: Option<u64>, key: String },
    Tap { line: usize, col: usize },
    Scroll { top: usize },
    Search { pattern: String, #[serde(default)] backwards: bool },
    Command { line: String },
    Switch { id: u64 },
    /// Ask the language server for completions at the cursor (reply `completion`).
    Complete,
    /// Insert item `index` of the last `completion` reply.
    CompleteAccept { index: usize, seq: Option<u64> },
    Buffers,
    /// Reply `register` with the yank register's text (selections joined by newlines), so the
    /// client can put a yank on the phone's clipboard.
    Register,
    /// Fill the yank register from the phone's clipboard (then `paste_after` pastes it).
    SetRegister { text: String },
    /// Literal, case-sensitive replace (one match, or `all` as one undo step).
    Replace { pattern: String, with: String, #[serde(default)] all: bool, seq: Option<u64> },
    /// Reply `preview` with the current buffer rendered as Markdown (unsaved edits included).
    Preview,
}

pub fn router(ctx: Ctx) -> Router {
    let shared = shared(ctx);
    spawn_background(shared.clone());
    Router::new()
        .route("/ws/edit", get(ws_edit))
        .route("/api/buffers", get(api_buffers))
        .with_state(shared)
}

fn shared(ctx: Ctx) -> Arc<Shared> {
    let loader = lang::init(&ctx.cfg.runtime);
    let (tx, _) = broadcast::channel(64);
    let mut ed = Editor::new(loader, ctx.cfg.root.clone());
    let (lsp_tx, lsp_rx) = tokio::sync::mpsc::unbounded_channel();
    if tokio::runtime::Handle::try_current().is_ok() {
        ed.lsp = Some(lsp::Manager::new(lsp_tx));
    }
    let mut last_saved = String::new();
    let mut restored_acks = HashMap::new();
    if let Some(s) = session::Session::load(&ctx.cfg.root) {
        let c = ctx.clone();
        restored_acks = s.acks();
        let warnings = s.restore(&mut ed, &|p| c.safe_path(p, false).ok());
        tracing::info!(buffers = ed.docs.len(), ?warnings, "editor session restored");
        if !warnings.is_empty() {
            ed.msg = Some((Level::Warn, warnings.join("; ")));
        }
        ed.ensure_cursor_in_view();
        last_saved = session::Session::capture(&ed).with_acks(restored_acks.clone()).to_json();
    }
    Arc::new(Shared {
        last_saved: Mutex::new(last_saved),
        ed: Mutex::new(ed),
        acks: Mutex::new(restored_acks),
        tx,
        lsp_rx: Mutex::new(Some(lsp_rx)),
        ctx,
    })
}

/// Debounced git-diff refresh and reload-on-disk-change.
fn spawn_background(sh: Arc<Shared>) {
    let s = sh.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_millis(250));
        let mut n: u64 = 0;
        let mut last_lsp = Value::Null;
        loop {
            tick.tick().await;
            n += 1;
            let lsp_now = {
                let mut ed = s.ed.lock();
                ed.sync_lsp();
                ed.lsp_status()
            };
            // Server state and $/progress changes reach the client at most 4 times a second.
            if lsp_now != last_lsp {
                last_lsp = lsp_now;
                let _ = s.tx.send(Push::Frame);
            }
            if n % 4 == 0 {
                persist(&s);
            }
            let changed = {
                let mut ed = s.ed.lock();
                let cur = ed.cur;
                let d = &mut ed.docs[cur];
                if d.diff_dirty.is_some_and(|t| t.elapsed() >= Duration::from_millis(300)) {
                    let before = d.diff.clone();
                    d.refresh_diff();
                    d.diff != before
                } else {
                    false
                }
            };
            if changed {
                let _ = s.tx.send(Push::Frame);
            }
        }
    });
    if let Some(mut lrx) = sh.lsp_rx.lock().take() {
        let s = sh.clone();
        tokio::spawn(async move {
            while let Some(ev) = lrx.recv().await {
                match ev {
                    lsp::Event::Ready => s.ed.lock().sync_lsp(),
                    lsp::Event::Diagnostics { server, path, diags } => {
                        if s.ed.lock().set_diagnostics(&server, &path, &diags) {
                            let _ = s.tx.send(Push::Frame);
                        }
                    }
                    lsp::Event::Exited { name } => tracing::warn!("language server {name} exited"),
                }
            }
        });
    }
    let mut rx = sh.ctx.bus.subscribe();
    tokio::spawn(async move {
        loop {
            let ev = match rx.recv().await {
                Ok(ev) => ev,
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => break,
            };
            let out = match ev {
                Event::FsChanged { paths } => sh.ed.lock().on_disk_change(&paths),
                Event::GitChanged { .. } => {
                    for d in sh.ed.lock().docs.iter_mut() {
                        d.invalidate_diff_base();
                    }
                    Outcome::default()
                }
                _ => Outcome::default(),
            };
            publish(&sh, out);
        }
    });
}

/// Write the session file if it changed (called about once a second).
fn persist(sh: &Shared) {
    let json = {
        let ed = sh.ed.lock();
        let acks = sh.acks.lock().clone();
        session::Session::capture(&ed).with_acks(acks).to_json()
    };
    let mut last = sh.last_saved.lock();
    if *last == json {
        return;
    }
    match session::save(&sh.ctx.cfg.root, &json) {
        Ok(()) => *last = json,
        Err(e) => tracing::warn!("saving editor session: {e}"),
    }
}

fn publish(sh: &Shared, out: Outcome) {
    for (level, text) in out.msgs {
        sh.ed.lock().msg = Some((level, text.clone()));
        let m = json!({"t": "msg", "level": level.as_str(), "text": text}).to_string();
        let _ = sh.tx.send(Push::Json(Arc::new(m)));
    }
    for p in out.saved {
        sh.ctx.publish(Event::Saved { path: p });
    }
    if out.frame {
        let _ = sh.tx.send(Push::Frame);
    }
}

async fn ws_edit(State(sh): State<Arc<Shared>>, ws: WebSocketUpgrade) -> Response {
    ws.max_message_size(1 << 20).on_upgrade(move |socket| session(sh, socket))
}

/// Open buffers for the quick switcher: `{"items":[{"id","path","name","project","modified","current"}]}`.
/// Switch with the `/ws/edit` message `{"t":"switch","id":N}` (or `open` with the path).
async fn api_buffers(State(sh): State<Arc<Shared>>) -> axum::Json<serde_json::Value> {
    let mut v = sh.ed.lock().buffers_json();
    if let Some(o) = v.as_object_mut() {
        o.remove("t");
    }
    axum::Json(v)
}

static ANON: AtomicU64 = AtomicU64::new(1);

fn render(sh: &Shared, client: &str) -> String {
    let ack = sh.acks.lock().get(client).copied().unwrap_or(0);
    frame::render(&sh.ed.lock(), ack).to_string()
}

async fn session(sh: Arc<Shared>, socket: WebSocket) {
    let (mut sink, mut stream) = socket.split();
    let mut rx = sh.tx.subscribe();
    // Connections without a client id still get their own ack counter.
    let mut client = format!("anon-{}", ANON.fetch_add(1, Ordering::Relaxed));
    loop {
        tokio::select! {
            msg = stream.next() => {
                let Some(Ok(msg)) = msg else { break };
                let text = match msg {
                    Message::Text(t) => t.to_string(),
                    Message::Close(_) => break,
                    _ => continue,
                };
                let reply = handle(&sh, &mut client, &text);
                // Flush what this message pushed before the direct reply, so replies stay in
                // order (clients use `buffers` as a barrier).
                let mut outs = Vec::new();
                loop {
                    match rx.try_recv() {
                        Ok(Push::Frame) | Err(broadcast::error::TryRecvError::Lagged(_)) => outs.push(render(&sh, &client)),
                        Ok(Push::Json(s)) => outs.push(s.to_string()),
                        Err(_) => break,
                    }
                }
                outs.extend(reply);
                let mut failed = false;
                for o in outs {
                    if sink.send(Message::Text(o.into())).await.is_err() { failed = true; break; }
                }
                if failed { break; }
            }
            push = rx.recv() => {
                let out = match push {
                    Ok(Push::Frame) | Err(broadcast::error::RecvError::Lagged(_)) => render(&sh, &client),
                    Ok(Push::Json(s)) => s.to_string(),
                    Err(_) => break,
                };
                if sink.send(Message::Text(out.into())).await.is_err() { break; }
            }
        }
    }
}

fn resolve(ctx: &Ctx, p: &str, write: bool) -> Result<PathBuf, String> {
    ctx.safe_path(p, write)
}

/// Handle one client message. Returns a reply for this connection only (hello frame, buffers
/// list, parse errors); everything else is broadcast so every connected client stays in sync.
pub fn handle(sh: &Arc<Shared>, client: &mut String, text: &str) -> Option<String> {
    let msg: In = match serde_json::from_str(text) {
        Ok(m) => m,
        Err(e) => return Some(json!({"t":"msg","level":"error","text":format!("bad message: {e}")}).to_string()),
    };
    let mut out = Outcome { frame: true, ..Default::default() };
    // seq handling: skip replays the server already applied.
    let fresh = |client: &str, seq: Option<u64>| -> bool {
        let Some(seq) = seq else { return true };
        let mut acks = sh.acks.lock();
        let last = acks.entry(client.to_string()).or_insert(0);
        if seq <= *last {
            return false;
        }
        *last = seq;
        true
    };
    if !matches!(msg, In::Hello { .. } | In::Resize { .. } | In::Scroll { .. } | In::Buffers | In::Register | In::Preview) {
        sh.ed.lock().msg = None;
    }
    match msg {
        In::Hello { rows, cols, client: id, last_seq } => {
            if let Some(id) = id.filter(|s| !s.is_empty() && s.len() <= 128) {
                *client = id;
            }
            if let Some(ls) = last_seq {
                let mut acks = sh.acks.lock();
                let e = acks.entry(client.clone()).or_insert(0);
                // Server restarted (no record): trust the client's counter so replays of
                // inputs the old process already applied are not applied twice.
                if *e == 0 {
                    *e = ls;
                }
            }
            sh.ed.lock().set_viewport(rows, cols.unwrap_or(40));
            return Some(render(sh, client));
        }
        In::Resize { rows, cols } => {
            let mut ed = sh.ed.lock();
            let c = cols.unwrap_or(ed.cols);
            ed.set_viewport(rows, c);
        }
        In::Open { path, line } => match resolve(&sh.ctx, &path, false) {
            Ok(abs) => {
                if let Err(e) = sh.ed.lock().open(&abs, line) {
                    out.msgs.push((Level::Error, e));
                }
            }
            Err(e) => out.msgs.push((Level::Error, e)),
        },
        In::Cmd { name, .. } if name == "goto_definition" || name == "hover" => {
            let (cap, method) = if name == "hover" {
                ("hoverProvider", "textDocument/hover")
            } else {
                ("definitionProvider", "textDocument/definition")
            };
            let req = sh.ed.lock().lsp_params(cap);
            match req {
                Err(e) => out.msgs.push((Level::Info, e)),
                Ok((server, params)) => {
                    let s = sh.clone();
                    let method = method.to_string();
                    tokio::spawn(async move {
                        let r = server.request(&method, params).await;
                        let mut o = Outcome { frame: true, ..Default::default() };
                        match (method.as_str(), r) {
                            (_, Err(e)) => o.msgs.push((Level::Warn, e)),
                            ("textDocument/hover", Ok(v)) => {
                                let text = lsp::hover_text(&v);
                                if text.is_empty() {
                                    o.msgs.push((Level::Info, "no hover info here".into()));
                                } else {
                                    let m = json!({"t": "hover", "text": text}).to_string();
                                    let _ = s.tx.send(Push::Json(Arc::new(m)));
                                    o.frame = false;
                                }
                            }
                            (_, Ok(v)) => {
                                if let Err(e) = s.ed.lock().apply_definition(&v) {
                                    o.msgs.push((Level::Info, e));
                                }
                            }
                        }
                        publish(&s, o);
                    });
                    out.frame = false;
                }
            }
        }
        In::Complete => {
            let req = sh.ed.lock().lsp_params("completionProvider");
            match req {
                Err(e) => out.msgs.push((Level::Info, e)),
                Ok((server, mut params)) => {
                    params["context"] = json!({"triggerKind": 1});
                    let s = sh.clone();
                    tokio::spawn(async move {
                        match server.request("textDocument/completion", params).await {
                            Ok(v) => {
                                let m = s.ed.lock().take_completion(&v).to_string();
                                let _ = s.tx.send(Push::Json(Arc::new(m)));
                            }
                            Err(e) => publish(&s, Outcome { msgs: vec![(Level::Warn, e)], ..Default::default() }),
                        }
                    });
                    out.frame = false;
                }
            }
        }
        In::CompleteAccept { index, seq } => {
            let mut ed = sh.ed.lock();
            if fresh(client, seq) {
                if let Err(e) = ed.accept_completion(index) {
                    out.msgs.push((Level::Warn, e));
                }
            }
        }
        In::Cmd { name, count } => {
            if let Err(e) = sh.ed.lock().cmd(&name, count.unwrap_or(1)) {
                let level = if e.starts_with("unknown command") || e == "no matches" { Level::Warn } else { Level::Error };
                out.msgs.push((level, e));
            }
        }
        In::Input { seq, text } => {
            // Hold the editor lock across the seq check and the edit so a session snapshot
            // always sees acks and text that agree.
            let mut ed = sh.ed.lock();
            if fresh(client, seq) {
                ed.input(&text);
            }
        }
        In::Key { seq, key } => {
            let mut ed = sh.ed.lock();
            if fresh(client, seq) {
                if let Err(e) = ed.key(&key) {
                    out.msgs.push((Level::Warn, e));
                }
            }
        }
        In::Replace { pattern, with, all, seq } => {
            let mut ed = sh.ed.lock();
            if fresh(client, seq) {
                match ed.replace(&pattern, &with, all) {
                    Ok(n) => out.msgs.push((Level::Info, format!("replaced {n}"))),
                    Err(e) => out.msgs.push((Level::Warn, e)),
                }
            }
        }
        In::Tap { line, col } => {
            let mut ed = sh.ed.lock();
            let c = frame::char_col_from_u16(ed.doc().text.slice(..), line, col);
            ed.tap(line, c);
        }
        In::Scroll { top } => sh.ed.lock().scroll_to(top),
        In::Search { pattern, backwards } => {
            let r = {
                let mut ed = sh.ed.lock();
                let r = ed.search(&pattern, backwards);
                ed.ensure_cursor_in_view();
                r
            };
            if let Err(e) = r {
                out.msgs.push((Level::Warn, e));
            }
        }
        In::Command { line } => {
            let ctx = sh.ctx.clone();
            let o = sh.ed.lock().command(&line, &|p, w| resolve(&ctx, p, w));
            out.msgs.extend(o.msgs);
            out.saved.extend(o.saved);
        }
        In::Buffers => return Some(sh.ed.lock().buffers_json().to_string()),
        In::Preview => {
            let ed = sh.ed.lock();
            let doc = ed.doc();
            let path = doc.path.as_deref().map(|p| engine::rel(&ed.root, p));
            let base = path.as_deref().and_then(|p| p.rsplit_once('/')).map(|(d, _)| d.to_string()).unwrap_or_default();
            let html = preview::render(&doc.text.to_string(), &base);
            return Some(json!({"t": "preview", "id": doc.id, "rev": doc.rev, "path": path, "html": html}).to_string());
        }
        In::Register => {
            let text = sh.ed.lock().registers().0.join("\n");
            return Some(json!({"t": "register", "text": text}).to_string());
        }
        In::SetRegister { text } => {
            sh.ed.lock().set_register(text);
            out.frame = false;
        }
        In::Switch { id } => {
            if let Err(e) = sh.ed.lock().switch_to(id) {
                out.msgs.push((Level::Error, e));
            }
        }
    }
    // Messages the engine set itself (e.g. "yanked 2 selections") also go out as `msg`.
    if out.msgs.is_empty() {
        if let Some(m) = sh.ed.lock().msg.clone() {
            out.msgs.push(m);
        }
    }
    publish(sh, out);
    None
}

#[cfg(test)]
mod tests;
