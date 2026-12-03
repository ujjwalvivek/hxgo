//! Shared context passed to every hxgo router: config + an in-process event bus.
use serde::Serialize;
use std::path::{Path, PathBuf};
use tokio::sync::broadcast;

#[derive(Clone, Debug)]
pub struct Config {
    /// Folder that holds one sub-folder per project (HXGO_ROOT, default %USERPROFILE%\projects).
    pub root: PathBuf,
    /// Helix runtime dir with queries/ and grammars/ (HXGO_RUNTIME, default <exe dir>/../../runtime or ./runtime).
    pub runtime: PathBuf,
    /// Static web build (HXGO_WEB, default ./web/dist relative to repo).
    pub web: PathBuf,
    /// Dev mode: skip the Tailscale identity header check (HXGO_DEV=1).
    pub dev: bool,
    /// Port opencode serve listens on (HXGO_OPENCODE_PORT, default 4096).
    pub opencode_port: u16,
}

/// Events every subsystem may publish or listen to.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum Event {
    /// Files changed on disk (absolute paths). Published by the watcher in services.
    FsChanged { paths: Vec<PathBuf> },
    /// The editor saved a file (absolute path). Lets git/tree refresh.
    Saved { path: PathBuf },
    /// Git state of a project probably changed (commit, stage, checkout...).
    GitChanged { project: String },
}

#[derive(Clone)]
pub struct Ctx {
    pub cfg: Config,
    pub bus: broadcast::Sender<Event>,
}

impl Ctx {
    pub fn new(cfg: Config) -> Self {
        let (bus, _) = broadcast::channel(256);
        Ctx { cfg, bus }
    }
    pub fn publish(&self, e: Event) {
        let _ = self.bus.send(e);
    }
    /// Resolve a project name to its folder; rejects anything that escapes root.
    pub fn project_dir(&self, project: &str) -> Option<PathBuf> {
        if project.is_empty() || project.contains(['/', '\\', ':']) || project.starts_with('.') {
            return None;
        }
        let p = self.cfg.root.join(project);
        p.is_dir().then_some(p)
    }
    /// Resolve a path the client sent ("project/rel/path" or absolute under root) to an absolute
    /// path inside root. Returns None if it escapes root.
    pub fn resolve(&self, path: &str) -> Option<PathBuf> {
        let p = Path::new(path);
        let abs = if p.is_absolute() { p.to_path_buf() } else { self.cfg.root.join(p) };
        let mut out = PathBuf::new();
        for c in abs.components() {
            match c {
                std::path::Component::ParentDir => { out.pop(); }
                std::path::Component::CurDir => {}
                c => out.push(c),
            }
        }
        out.starts_with(&self.cfg.root).then_some(out)
    }
    /// Inverse of resolve: "project/rel/path" with forward slashes.
    pub fn rel(&self, abs: &Path) -> String {
        abs.strip_prefix(&self.cfg.root).unwrap_or(abs).to_string_lossy().replace('\\', "/")
    }
}
