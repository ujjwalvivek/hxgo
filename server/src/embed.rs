//! Single-binary release (`--features embed`): the web app and the tree-sitter runtime
//! (grammars + queries) are built into the exe. The runtime is unpacked once to
//! `~/.cache/hxgo/runtime-<version>-<size>` (Windows: `%LOCALAPPDATA%\hxgo\...`) on first start.
use axum::{
    http::{header, StatusCode, Uri},
    response::{IntoResponse, Response},
};
use std::path::PathBuf;

#[derive(rust_embed::RustEmbed)]
#[folder = "../web/dist"]
struct Web;

static RUNTIME_ZIP: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/runtime.zip"));

/// Serve a file of the built-in web app; unknown paths get index.html (SPA).
pub async fn web(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let (file, name) = match Web::get(path).filter(|_| !path.is_empty()) {
        Some(f) => (f, path),
        None => match Web::get("index.html") {
            Some(f) => (f, "index.html"),
            None => return StatusCode::NOT_FOUND.into_response(),
        },
    };
    let _ = name;
    ([(header::CONTENT_TYPE, file.metadata.mimetype().to_string())], file.data.into_owned()).into_response()
}

/// Unpack the built-in runtime if needed and return its folder.
pub fn runtime() -> Option<PathBuf> {
    let cache = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
    };
    let base = cache.unwrap_or_else(std::env::temp_dir).join("hxgo");
    let dir = base.join(format!("runtime-{}-{}", env!("CARGO_PKG_VERSION"), RUNTIME_ZIP.len()));
    if dir.join(".ok").exists() {
        return Some(dir);
    }
    let tmp = base.join(format!("runtime-unpacking-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let res = (|| -> anyhow::Result<()> {
        std::fs::create_dir_all(&tmp)?;
        zip::ZipArchive::new(std::io::Cursor::new(RUNTIME_ZIP))?.extract(&tmp)?;
        std::fs::write(tmp.join(".ok"), b"")?;
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::rename(&tmp, &dir)?;
        Ok(())
    })();
    match res {
        Ok(()) => {
            tracing::info!(dir = %dir.display(), "unpacked built-in runtime");
            Some(dir)
        }
        Err(e) => {
            tracing::error!("could not unpack the built-in runtime: {e:#}");
            let _ = std::fs::remove_dir_all(&tmp);
            None
        }
    }
}
