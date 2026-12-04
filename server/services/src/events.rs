//! File watcher (notify) feeding the event bus, and `/ws/events` pushing bus events to the phone.
use crate::{files::is_skipped, S};
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    response::Response,
    routing::get,
    Router,
};
use hxgo_common::{Ctx, Event};
use notify::{RecursiveMode, Watcher};
use serde_json::json;
use std::{collections::BTreeSet, path::PathBuf, time::Duration};
use tokio::sync::{broadcast, mpsc};

pub fn routes() -> Router<S> {
    Router::new().route("/ws/events", get(ws))
}

/// Watch the projects root. Bursts are debounced (150 ms). Changes inside `.git` become
/// `GitChanged` (commit/checkout from the terminal); changes in skipped folders are dropped.
pub fn start_watcher(ctx: Ctx) {
    let (tx, mut rx) = mpsc::unbounded_channel::<PathBuf>();
    let root = ctx.cfg.root.clone();
    let watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if let Ok(ev) = res {
            if matches!(ev.kind, notify::EventKind::Access(_)) {
                return;
            }
            for p in ev.paths {
                let _ = tx.send(p);
            }
        }
    });
    let mut watcher = match watcher {
        Ok(w) => w,
        Err(e) => return tracing::error!("file watcher unavailable: {e}"),
    };
    if let Err(e) = watcher.watch(&root, RecursiveMode::Recursive) {
        return tracing::error!("cannot watch {}: {e}", root.display());
    }
    tokio::spawn(async move {
        let _keep = watcher;
        while let Some(first) = rx.recv().await {
            let mut batch = vec![first];
            let deadline = tokio::time::sleep(Duration::from_millis(150));
            tokio::pin!(deadline);
            loop {
                tokio::select! {
                    _ = &mut deadline => break,
                    p = rx.recv() => match p { Some(p) => batch.push(p), None => break },
                }
            }
            let (paths, git) = classify(&ctx, batch);
            for project in git {
                ctx.publish(Event::GitChanged { project });
            }
            if !paths.is_empty() {
                ctx.publish(Event::FsChanged { paths: paths.into_iter().collect() });
            }
        }
    });
}

/// Split raw watcher paths into visible file changes and projects whose git state moved.
fn classify(ctx: &Ctx, batch: Vec<PathBuf>) -> (BTreeSet<PathBuf>, BTreeSet<String>) {
    let mut paths = BTreeSet::new();
    let mut git = BTreeSet::new();
    for p in batch {
        let Ok(rel) = p.strip_prefix(&ctx.cfg.root) else { continue };
        let parts: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
        let Some(project) = parts.first() else { continue };
        // Only real projects: skips <root>/.hxgo (editor session, rewritten often) and other dot folders.
        if parts.len() > 1 && !hxgo_common::valid_name(project) {
            continue;
        }
        if let Some(i) = parts.iter().position(|c| is_skipped(c)) {
            // .git/index, HEAD, refs/* moving means status/branch changed; objects/ and locks don't.
            if parts[i].eq_ignore_ascii_case(".git") {
                let inner = &parts[i + 1..];
                let interesting = match inner.first().map(String::as_str) {
                    Some("index" | "HEAD" | "refs" | "packed-refs" | "FETCH_HEAD" | "ORIG_HEAD" | "MERGE_HEAD") => true,
                    _ => false,
                };
                if interesting && !inner.last().is_some_and(|l| l.ends_with(".lock")) {
                    git.insert(project.clone());
                }
            }
            continue;
        }
        paths.insert(p);
    }
    (paths, git)
}

/// Keeps the per-project file cache (for /api/find) in step with the bus.
pub fn start_cache_invalidation(s: S) {
    let mut rx = s.ctx.bus.subscribe();
    tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(Event::FsChanged { paths }) => {
                    let mut cache = s.files.lock().unwrap();
                    for p in paths {
                        if let Some(project) = s.ctx.rel(&p).split('/').next() {
                            cache.remove(project);
                        }
                    }
                }
                Ok(_) => {}
                Err(broadcast::error::RecvError::Lagged(_)) => s.files.lock().unwrap().clear(),
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });
}

async fn ws(State(s): State<S>, h: axum::http::HeaderMap, uri: axum::http::Uri, up: WebSocketUpgrade) -> Response {
    let client = crate::session::client_of(&h, &uri);
    up.max_message_size(64 * 1024).on_upgrade(move |sock| async move {
        let sess = crate::session::get_session();
        if let Some(c) = &client {
            sess.socket_opened(c);
        }
        pump(s, sock, client.clone()).await;
        if let Some(c) = &client {
            sess.socket_closed(c);
        }
    })
}

fn wire(ctx: &Ctx, e: &Event) -> serde_json::Value {
    match e {
        Event::FsChanged { paths } => json!({ "t": "fs_changed", "paths": paths.iter().map(|p| ctx.rel(p)).collect::<Vec<_>>() }),
        Event::Saved { path } => json!({ "t": "saved", "path": ctx.rel(path) }),
        Event::GitChanged { project } => json!({ "t": "git_changed", "project": project }),
    }
}

async fn pump(s: S, mut sock: WebSocket, client: Option<String>) {
    let mut rx = s.ctx.bus.subscribe();
    let me = client.clone();
    let evicted = async move {
        match me {
            Some(c) => crate::session::evicted(&c).await,
            None => std::future::pending().await,
        }
    };
    tokio::pin!(evicted);
    loop {
        tokio::select! {
            by = &mut evicted => {
                crate::session::send_evicted(&mut sock, &by).await;
                break;
            }
            ev = rx.recv() => {
                let msg = match ev {
                    Ok(e) => wire(&s.ctx, &e),
                    // Missed some: tell the client to refresh everything.
                    Err(broadcast::error::RecvError::Lagged(_)) => json!({ "t": "fs_changed", "paths": [] }),
                    Err(broadcast::error::RecvError::Closed) => break,
                };
                if sock.send(Message::Text(msg.to_string().into())).await.is_err() {
                    break;
                }
            }
            m = sock.recv() => match m {
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                _ => {}
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hxgo_common::Config;

    #[test]
    fn classify_paths() {
        let root = PathBuf::from("/r");
        let ctx = Ctx::new(Config { root: root.clone(), runtime: root.clone(), web: root.clone(), dev: true, opencode_port: 1 });
        let (p, g) = classify(
            &ctx,
            vec![
                root.join("a/src/main.rs"),
                root.join("a/target/debug/x"),
                root.join("a/.git/index"),
                root.join("a/.git/index.lock"),
                root.join("b/.git/objects/ab/cd"),
                root.join("b/node_modules/x/y.js"),
                PathBuf::from("/elsewhere/z"),
                root.join(".hxgo/editor-session.json"),
            ],
        );
        assert_eq!(p.into_iter().collect::<Vec<_>>(), vec![root.join("a/src/main.rs")]);
        assert_eq!(g.into_iter().collect::<Vec<_>>(), vec!["a".to_string()]);
    }
}
