//! Shared context passed to every hxgo router: config + an in-process event bus.
use serde::Serialize;
use std::path::{Path, PathBuf};
use tokio::sync::broadcast;

pub mod serverlog;

#[derive(Clone, Debug)]
pub struct Config {
    /// Folder that holds one sub-folder per project (HXGO_ROOT, default %USERPROFILE%\.devlogs).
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
    /// Resolve a project name to its folder; rejects bad names, non-dirs, and links that leave root.
    pub fn project_dir(&self, project: &str) -> Option<PathBuf> {
        if !valid_name(project) {
            return None;
        }
        let p = self.cfg.root.join(project);
        (p.is_dir() && inside_root(&self.cfg.root, &p)).then_some(p)
    }

    /// The safe way to turn a wire path ("project/rel/path") into an absolute path.
    /// Rules: relative, forward or back slashes, at least `project/name`, no `.`/`..`/empty parts,
    /// no Windows device names, `:` (alternate data streams), trailing dots/spaces or control chars.
    /// `write` also refuses anything inside `.git/` or `.hxgo-trash/`. Finally the deepest existing
    /// ancestor is canonicalized and must still be inside the canonical root, so junctions and
    /// symlinks can't lead outside.
    pub fn safe_path(&self, wire: &str, write: bool) -> Result<PathBuf, String> {
        let parts = split_wire(wire)?;
        if parts.len() < 2 {
            return Err(format!("{wire}: expected project/path"));
        }
        if !valid_name(parts[0]) {
            return Err(format!("{wire}: bad project name"));
        }
        if write && parts[1..].iter().any(|c| c.eq_ignore_ascii_case(".git") || c.eq_ignore_ascii_case(TRASH)) {
            return Err(format!("{wire}: refusing to write inside .git or {TRASH}"));
        }
        let mut abs = self.cfg.root.clone();
        abs.extend(&parts);
        if !inside_root(&self.cfg.root, &abs) {
            return Err(format!("{wire}: leads outside the projects folder"));
        }
        Ok(abs)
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

/// Per-project trash folder used instead of hard deletes.
pub const TRASH: &str = ".hxgo-trash";

/// Where hxgo keeps its saved state (editor session, terminals, UI state): `HXGO_DATA`, else
/// `%LOCALAPPDATA%\hxgo` on Windows, else `$XDG_DATA_HOME/hxgo` or `~/.local/share/hxgo`. One answer
/// for every part of the server, and never inside the runtime folder, which a release replaces.
pub fn data_home() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("HXGO_DATA") {
        return Some(PathBuf::from(d));
    }
    if cfg!(windows) {
        return std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("hxgo"));
    }
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        .map(|d| d.join("hxgo"))
}

/// Split a wire path into checked components.
pub fn split_wire(wire: &str) -> Result<Vec<&str>, String> {
    if wire.is_empty() || wire.starts_with(['/', '\\']) || wire.contains(':') {
        return Err(format!("{wire}: must be a relative project path"));
    }
    let parts: Vec<&str> = wire.split(['/', '\\']).filter(|c| !c.is_empty()).collect();
    for c in &parts {
        if !valid_component(c) {
            return Err(format!("{wire}: bad path part {c:?}"));
        }
    }
    Ok(parts)
}

/// A single file or folder name that is safe on Windows.
pub fn valid_component(c: &str) -> bool {
    if c.is_empty() || c == "." || c == ".." || c.len() > 255 {
        return false;
    }
    if c.ends_with('.') || c.ends_with(' ') || c.starts_with(' ') {
        return false;
    }
    if c.chars().any(|ch| ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '|' | '?' | '*' | '/' | '\\')) {
        return false;
    }
    let stem = c.split('.').next().unwrap_or("").to_ascii_uppercase();
    let stem = stem.trim_end();
    const DEV: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];
    if DEV.contains(&stem) {
        return false;
    }
    if (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.len() == 4 {
        let d = stem.as_bytes()[3];
        if d.is_ascii_digit() || matches!(stem.chars().nth(3), Some('¹' | '²' | '³')) {
            return false;
        }
    }
    true
}

/// Project names: 1-64 chars of letters, digits, `-`, `_`, `.`, not starting with `.`.
pub fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && !s.starts_with('.')
        && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && valid_component(s)
}

/// Canonicalize without the `\\?\` prefix Windows adds.
pub fn canonical(p: &Path) -> std::io::Result<PathBuf> {
    let c = std::fs::canonicalize(p)?;
    let s = c.to_string_lossy();
    Ok(match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => PathBuf::from(rest),
        _ => c,
    })
}

fn norm(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    if cfg!(windows) { s.to_lowercase() } else { s }
}

/// True when `p` (which may not exist yet) is inside `root` after resolving links on the deepest
/// existing ancestor. Compared case-insensitively on Windows.
pub fn inside_root(root: &Path, p: &Path) -> bool {
    let Ok(root_c) = canonical(root) else { return false };
    let mut existing = p.to_path_buf();
    let mut tail = Vec::new();
    while !existing.exists() {
        match (existing.file_name().map(|n| n.to_owned()), existing.parent()) {
            (Some(n), Some(parent)) => {
                tail.push(n);
                existing = parent.to_path_buf();
            }
            _ => return false,
        }
    }
    let Ok(mut c) = canonical(&existing) else { return false };
    for n in tail.into_iter().rev() {
        c.push(n);
    }
    let (r, c) = (norm(&root_c), norm(&c));
    c == r || c.starts_with(&(r.trim_end_matches('/').to_string() + "/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn components() {
        for bad in ["..", ".", "CON", "nul.txt", "com1", "a:b", "x.", "x ", "a*b", "LPT9.log"] {
            assert!(!valid_component(bad), "{bad}");
        }
        for ok in ["main.rs", ".gitignore", "console.log", "com10", "a b"] {
            assert!(valid_component(ok), "{ok}");
        }
        assert!(split_wire("p/../x").is_err());
        assert!(split_wire("/abs").is_err());
        assert!(split_wire("C:/x").is_err());
        assert_eq!(split_wire("p\\src/main.rs").unwrap(), vec!["p", "src", "main.rs"]);
    }

    #[test]
    fn links_cannot_escape() {
        let base = std::env::temp_dir().join(format!("hxgo-common-{}", std::process::id()));
        let root = base.join("root");
        let out = base.join("outside");
        std::fs::create_dir_all(root.join("p/src")).unwrap();
        std::fs::create_dir_all(&out).unwrap();
        let ctx = Ctx::new(Config {
            root: canonical(&root).unwrap(),
            runtime: base.clone(),
            web: base.clone(),
            dev: false,
            opencode_port: 1,
        });
        assert!(ctx.safe_path("p/src/new.rs", true).is_ok());
        assert!(ctx.safe_path("p", true).is_err());
        assert!(ctx.safe_path("p/.git/hooks/pre-commit", true).is_err());
        assert!(ctx.safe_path("p/.git/HEAD", false).is_ok());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&out, root.join("p/link")).unwrap();
            assert!(ctx.safe_path("p/link/x", true).is_err());
            assert!(ctx.safe_path("p/link", false).is_err());
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}
