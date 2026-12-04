//! One phone at a time. Each browser keeps a client id (localStorage `hx.client`) and sends it as
//! `X-Hxgo-Client` on fetches and `?client=` on every WebSocket. The first client holds hxgo. Another
//! client gets, on a WebSocket, a text frame `{"t":"busy","by":"iPhone Safari","since":ms}` and close
//! code 4409; on a fetch, 409 `{"error":"hxgo is connected elsewhere","code":"busy","by","since"}`.
//! Taking over: `?takeover=1` on a socket, `X-Hxgo-Takeover: 1` on a fetch, or
//! `POST /api/session {"take":true}`. The old holder's /ws/events and /ws/pty sockets then get
//! `{"t":"evicted","by":…}` and close with 4410 (the client closes its /ws/edit itself). The same
//! client id is always let back in, and the holder is released 30 s after its last socket closes.
//! Requests without a client id (scripts, tests) are not limited.
use crate::{util::now_ms, S};
use axum::{
    extract::State,
    http::{HeaderMap, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;
use std::sync::{Mutex, OnceLock};
use tokio::sync::watch;

const AWAY_MS: u64 = 30_000;

pub fn routes() -> Router<S> {
    Router::new().route("/api/session", get(status).post(claim))
}

struct Inner {
    owner: Option<String>,
    /// Short description of the holder's browser, e.g. "iPhone Safari".
    by: String,
    since: u64,
    last_seen: u64,
    /// Live /ws/events sockets of the owner.
    sockets: usize,
}

pub struct Session {
    inner: Mutex<Inner>,
    /// Current (owner, by), for sockets to notice a takeover.
    pub owner_tx: watch::Sender<Option<(String, String)>>,
}

pub fn get_session() -> &'static Session {
    static S: OnceLock<Session> = OnceLock::new();
    S.get_or_init(|| Session {
        inner: Mutex::new(Inner { owner: None, by: String::new(), since: 0, last_seen: 0, sockets: 0 }),
        owner_tx: watch::channel(None).0,
    })
}

pub fn valid_client(c: &str) -> bool {
    !c.is_empty() && c.len() <= 64 && c.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
}

fn query<'a>(uri: &'a Uri, key: &str) -> Option<&'a str> {
    uri.query()?.split('&').find_map(|kv| kv.strip_prefix(key)?.strip_prefix('='))
}

/// Client id from the header or the `client` query param.
pub fn client_of(h: &HeaderMap, uri: &Uri) -> Option<String> {
    if let Some(v) = h.get("x-hxgo-client").and_then(|v| v.to_str().ok()) {
        return Some(v.to_string());
    }
    query(uri, "client").map(str::to_owned)
}

pub fn wants_takeover(h: &HeaderMap, uri: &Uri) -> bool {
    h.get("x-hxgo-takeover").and_then(|v| v.to_str().ok()) == Some("1") || query(uri, "takeover") == Some("1")
}

/// "iPhone Safari", "Android Chrome", "Windows Edge"... from the User-Agent.
pub fn short_ua(h: &HeaderMap) -> String {
    let ua = h.get("user-agent").and_then(|v| v.to_str().ok()).unwrap_or("");
    let device = ["iPhone", "iPad", "Android", "Windows", "Macintosh", "Linux"]
        .into_iter()
        .find(|d| ua.contains(d))
        .map(|d| if d == "Macintosh" { "Mac" } else { d })
        .unwrap_or("another device");
    let browser = if ua.contains("Edg/") {
        "Edge"
    } else if ua.contains("Firefox/") || ua.contains("FxiOS") {
        "Firefox"
    } else if ua.contains("Chrome/") || ua.contains("CriOS") {
        "Chrome"
    } else if ua.contains("Safari/") {
        "Safari"
    } else {
        ""
    };
    format!("{device} {browser}").trim().to_string()
}

pub enum Verdict {
    Ok,
    Elsewhere { by: String, since: u64 },
}

impl Session {
    /// Called for every guarded request that carries a client id.
    pub fn admit(&self, client: &str, take: bool, by: &str) -> Verdict {
        let now = now_ms();
        let mut i = self.inner.lock().unwrap();
        let free = match &i.owner {
            None => true,
            Some(o) if o == client => {
                i.last_seen = now;
                return Verdict::Ok;
            }
            Some(_) => i.sockets == 0 && now.saturating_sub(i.last_seen) > AWAY_MS,
        };
        if free || take {
            i.owner = Some(client.to_string());
            i.by = by.to_string();
            i.since = now;
            i.last_seen = now;
            i.sockets = 0;
            drop(i);
            self.owner_tx.send_replace(Some((client.to_string(), by.to_string())));
            tracing::info!(client, take, "session owner changed");
            Verdict::Ok
        } else {
            Verdict::Elsewhere { by: i.by.clone(), since: i.since }
        }
    }

    #[cfg(test)]
    pub fn is_owner(&self, client: &str) -> bool {
        self.inner.lock().unwrap().owner.as_deref() == Some(client)
    }

    pub fn socket_opened(&self, client: &str) {
        let mut i = self.inner.lock().unwrap();
        if i.owner.as_deref() == Some(client) {
            i.sockets += 1;
            i.last_seen = now_ms();
        }
    }

    pub fn socket_closed(&self, client: &str) {
        let mut i = self.inner.lock().unwrap();
        if i.owner.as_deref() == Some(client) {
            i.sockets = i.sockets.saturating_sub(1);
            i.last_seen = now_ms();
        }
    }
}

/// The refusal for a fetch: 409 JSON.
pub fn busy_http(by: &str, since: u64) -> Response {
    (
        StatusCode::CONFLICT,
        Json(json!({ "error": "hxgo is connected elsewhere", "code": "busy", "by": by, "since": since })),
    )
        .into_response()
}

/// The refusal for a WebSocket: accept, send `{"t":"busy"}`, close 4409, so the browser can tell why.
pub fn busy_ws(up: axum::extract::ws::WebSocketUpgrade, by: String, since: u64) -> Response {
    use axum::extract::ws::{CloseFrame, Message};
    up.on_upgrade(move |mut sock| async move {
        let _ = sock.send(Message::Text(json!({ "t": "busy", "by": by, "since": since }).to_string().into())).await;
        let _ = sock.send(Message::Close(Some(CloseFrame { code: 4409, reason: "busy".into() }))).await;
    })
}

/// For a socket that belongs to `client`: resolves when someone else takes over, with their `by`.
pub async fn evicted(client: &str) -> String {
    let mut rx = get_session().owner_tx.subscribe();
    loop {
        if let Some((owner, by)) = rx.borrow_and_update().clone() {
            if owner != client {
                return by;
            }
        }
        if rx.changed().await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

/// Send `{"t":"evicted"}` and close 4410.
pub async fn send_evicted(sock: &mut axum::extract::ws::WebSocket, by: &str) {
    use axum::extract::ws::{CloseFrame, Message};
    let _ = sock.send(Message::Text(json!({ "t": "evicted", "by": by }).to_string().into())).await;
    let _ = sock.send(Message::Close(Some(CloseFrame { code: 4410, reason: "evicted".into() }))).await;
}

/// Paths the single-session rule applies to.
pub fn limited(path: &str) -> bool {
    (path.starts_with("/api/") || path.starts_with("/ws/")) && path != "/api/session"
}

async fn status(h: HeaderMap) -> Json<serde_json::Value> {
    let i = get_session().inner.lock().unwrap();
    let me = h.get("x-hxgo-client").and_then(|v| v.to_str().ok());
    Json(json!({
        "owner": me.is_some() && i.owner.as_deref() == me,
        "taken": i.owner.is_some(),
        "by": i.by,
        "since": i.since,
        "last_seen": i.last_seen,
        "connected": i.sockets > 0,
    }))
}

#[derive(Deserialize)]
struct ClaimB {
    #[serde(default)]
    take: bool,
}

/// `POST /api/session {"take":false}`: become the owner if free; `{"take":true}` takes over.
async fn claim(State(_s): State<S>, h: HeaderMap, Json(b): Json<ClaimB>) -> Response {
    let Some(client) = h.get("x-hxgo-client").and_then(|v| v.to_str().ok()).filter(|c| valid_client(c)) else {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "X-Hxgo-Client header required" }))).into_response();
    };
    match get_session().admit(client, b.take, &short_ua(&h)) {
        Verdict::Ok => Json(json!({ "owner": true })).into_response(),
        Verdict::Elsewhere { by, since } => busy_http(&by, since),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_owner_with_takeover() {
        let s = Session {
            inner: Mutex::new(Inner { owner: None, by: String::new(), since: 0, last_seen: 0, sockets: 0 }),
            owner_tx: watch::channel(None).0,
        };
        assert!(matches!(s.admit("phone", false, "iPhone Safari"), Verdict::Ok));
        s.socket_opened("phone");
        assert!(matches!(s.admit("laptop", false, "Windows Edge"), Verdict::Elsewhere { .. }));
        assert!(matches!(s.admit("laptop", true, "Windows Edge"), Verdict::Ok));
        assert!(s.is_owner("laptop"));
        assert!(matches!(s.admit("phone", false, "iPhone Safari"), Verdict::Elsewhere { .. }));
        // Owner gone for longer than AWAY_MS: the next client gets it without asking.
        s.inner.lock().unwrap().last_seen = now_ms() - AWAY_MS - 1;
        assert!(matches!(s.admit("phone", false, "iPhone Safari"), Verdict::Ok));
    }
}

#[test]
fn ua_names() {
    let mut h = HeaderMap::new();
    h.insert("user-agent", "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1".parse().unwrap());
    assert_eq!(short_ua(&h), "iPhone Safari");
    h.insert("user-agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36 Edg/130.0".parse().unwrap());
    assert_eq!(short_ua(&h), "Windows Edge");
}
