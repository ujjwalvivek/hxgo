use axum::{
    extract::ws::{Message, WebSocket, WebSocketUpgrade},
    http::HeaderMap,
    response::{Html, IntoResponse},
    routing::get,
    Router,
};
use futures_util::{SinkExt, StreamExt};
use portable_pty::{native_pty_system, CommandBuilder, PtySize};
use std::io::{Read, Write};

const INDEX: &str = include_str!("../web/index.html");

#[tokio::main]
async fn main() {
    let app = Router::new()
        .route("/", get(|| async { Html(INDEX) }))
        .route("/echo", get(echo))
        .route("/pty", get(pty));
    let l = tokio::net::TcpListener::bind("127.0.0.1:8787").await.unwrap();
    println!("hxgo spike on http://127.0.0.1:8787");
    axum::serve(l, app).await.unwrap();
}

// Echo: server replies with the same text immediately (latency probe).
async fn echo(ws: WebSocketUpgrade, h: HeaderMap) -> impl IntoResponse {
    // Tailscale serve injects identity headers; log them to verify auth path.
    let who = h.get("tailscale-user-login").and_then(|v| v.to_str().ok()).unwrap_or("(none)").to_string();
    println!("echo connect, tailscale-user-login = {who}");
    ws.on_upgrade(|mut s: WebSocket| async move {
        while let Some(Ok(m)) = s.recv().await {
            if let Message::Text(t) = m {
                if s.send(Message::Text(t)).await.is_err() { break; }
            }
        }
    })
}

// pwsh over ConPTY. Client messages: JSON {"i":"data"} or {"r":[cols,rows]}
async fn pty(ws: WebSocketUpgrade) -> impl IntoResponse {
    ws.on_upgrade(|socket: WebSocket| async move {
        let pair = native_pty_system()
            .openpty(PtySize { rows: 24, cols: 80, pixel_width: 0, pixel_height: 0 })
            .unwrap();
        let mut cmd = CommandBuilder::new("pwsh.exe");
        cmd.arg("-NoLogo");
        let mut child = pair.slave.spawn_command(cmd).unwrap();
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader().unwrap();
        let mut writer = pair.master.take_writer().unwrap();
        let master = pair.master;
        let (mut tx, mut rx) = socket.split();
        let (out_tx, mut out_rx) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();
        std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 || out_tx.send(buf[..n].to_vec()).is_err() { break; }
            }
        });
        let send = tokio::spawn(async move {
            while let Some(b) = out_rx.recv().await {
                if tx.send(Message::Text(String::from_utf8_lossy(&b).into_owned().into())).await.is_err() { break; }
            }
        });
        while let Some(Ok(m)) = rx.next().await {
            if let Message::Text(t) = m {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) {
                    if let Some(i) = v.get("i").and_then(|x| x.as_str()) {
                        let _ = writer.write_all(i.as_bytes());
                    } else if let Some(r) = v.get("r").and_then(|x| x.as_array()) {
                        let c = r[0].as_u64().unwrap_or(80) as u16;
                        let rw = r[1].as_u64().unwrap_or(24) as u16;
                        let _ = master.resize(PtySize { rows: rw, cols: c, pixel_width: 0, pixel_height: 0 });
                    }
                }
            }
        }
        let _ = child.kill();
        send.abort();
    })
}
