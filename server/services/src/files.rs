//! Projects, the file tree, fuzzy find (nucleo) and file operations.
use crate::{
    git,
    util::{bad, now_ms, ApiErr, ApiResult},
    S,
};
use axum::{
    extract::{Query, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use hxgo_common::{valid_name, Ctx, Event, TRASH};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::Arc,
    time::UNIX_EPOCH,
};

/// Folders never shown or searched.
pub const SKIP_DIRS: [&str; 4] = [".git", "target", "node_modules", TRASH];
/// Upper bound on files listed per project, so a stray huge folder can't stall the phone.
const MAX_FILES: usize = 50_000;

pub fn routes() -> Router<S> {
    Router::new()
        .route("/api/projects", get(projects).post(create_project))
        .route("/api/tree", get(tree))
        .route("/api/find", get(find))
        .route("/api/grep", get(grep))
        .route("/api/raw", get(raw))
        .route("/api/upload", post(upload).layer(axum::extract::DefaultBodyLimit::max(RAW_MAX as usize)))
        .route("/api/switch", post(switch))
        .route("/api/file", post(new_file))
        .route("/api/mkdir", post(mkdir))
        .route("/api/rename", post(rename))
        .route("/api/delete", post(delete))
}

pub fn is_skipped(name: &str) -> bool {
    SKIP_DIRS.iter().any(|s| s.eq_ignore_ascii_case(name))
}

fn mtime_ms(p: &Path) -> u64 {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn project_json(dir: &Path, name: &str) -> Value {
    json!({ "name": name, "git": dir.join(".git").exists(), "modified": mtime_ms(dir) })
}

fn project_of(ctx: &Ctx, name: &str) -> ApiResult<PathBuf> {
    ctx.project_dir(name).ok_or_else(|| ApiErr(StatusCode::NOT_FOUND, format!("no project {name:?}")))
}

fn safe(ctx: &Ctx, wire: &str, write: bool) -> ApiResult<PathBuf> {
    ctx.safe_path(wire, write).map_err(bad)
}

// --- projects --------------------------------------------------------------------------------

async fn projects(State(s): State<S>) -> ApiResult<Json<Value>> {
    let root = s.ctx.cfg.root.clone();
    let list = tokio::task::spawn_blocking(move || -> std::io::Result<Vec<Value>> {
        let mut v = Vec::new();
        for e in std::fs::read_dir(&root)? {
            let e = e?;
            let name = e.file_name().to_string_lossy().to_string();
            if e.file_type()?.is_dir() && valid_name(&name) {
                v.push(project_json(&e.path(), &name));
            }
        }
        v.sort_by_key(|p| std::cmp::Reverse(p["modified"].as_u64().unwrap_or(0)));
        Ok(v)
    })
    .await
    .map_err(anyhow::Error::from)??;
    Ok(Json(json!({ "root": s.ctx.cfg.root.to_string_lossy(), "projects": list })))
}

#[derive(Deserialize)]
struct NewProject {
    name: String,
    #[serde(default = "yes")]
    git: bool,
}
fn yes() -> bool {
    true
}

async fn create_project(State(s): State<S>, Json(b): Json<NewProject>) -> ApiResult<Json<Value>> {
    let name = b.name.trim();
    if !valid_name(name) {
        return Err(bad("project names use letters, digits, - _ . (max 64)"));
    }
    let dir = s.ctx.cfg.root.join(name);
    if dir.exists() {
        return Err(ApiErr(StatusCode::CONFLICT, format!("{name} already exists")));
    }
    std::fs::create_dir(&dir)?;
    if b.git {
        git::init(&dir).await?;
    }
    s.ctx.publish(Event::FsChanged { paths: vec![dir.clone()] });
    Ok(Json(project_json(&dir, name)))
}

// --- walking ---------------------------------------------------------------------------------

/// Walk a project like the tree and finder see it: .gitignore honoured (even outside git),
/// dotfiles shown, SKIP_DIRS pruned. Yields (absolute path, is_dir), not the project dir itself.
pub fn walk(dir: &Path, mut f: impl FnMut(&Path, bool) -> bool) {
    let w = ignore::WalkBuilder::new(dir)
        .hidden(false)
        .parents(false)
        .require_git(false)
        .follow_links(false)
        .filter_entry(|e| !is_skipped(&e.file_name().to_string_lossy()))
        .build();
    for e in w.flatten() {
        if e.depth() == 0 {
            continue;
        }
        let is_dir = e.file_type().is_some_and(|t| t.is_dir());
        if !f(e.path(), is_dir) {
            break;
        }
    }
}

/// All files of one project as wire paths, cached until the watcher sees a change.
pub fn project_files(s: &S, project: &str, dir: &Path) -> Arc<Vec<String>> {
    if let Some(v) = s.files.lock().unwrap().get(project) {
        return v.clone();
    }
    let mut v = Vec::new();
    walk(dir, |p, is_dir| {
        if !is_dir {
            v.push(s.ctx.rel(p));
        }
        v.len() < MAX_FILES
    });
    let v = Arc::new(v);
    s.files.lock().unwrap().insert(project.to_string(), v.clone());
    v
}

// --- tree ------------------------------------------------------------------------------------

#[derive(Deserialize)]
struct ProjectQ {
    project: String,
}

#[derive(Default)]
struct Node {
    dir: bool,
    git: Option<char>,
    children: BTreeMap<String, Node>,
}

#[derive(Serialize)]
struct Out {
    name: String,
    path: String,
    dir: bool,
    git: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    children: Option<Vec<Out>>,
}

fn out(name: String, path: String, n: Node) -> Out {
    let children = n.dir.then(|| {
        let mut v: Vec<Out> = n
            .children
            .into_iter()
            .map(|(k, c)| {
                let p = format!("{path}/{k}");
                out(k, p, c)
            })
            .collect();
        v.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
        v
    });
    Out { name, path, dir: n.dir, git: n.git.map(String::from), children }
}

async fn tree(State(s): State<S>, Query(q): Query<ProjectQ>) -> ApiResult<Json<Out>> {
    let dir = project_of(&s.ctx, &q.project)?;
    let marks = git::status_marks(&dir).await.unwrap_or_default();
    let project = q.project.clone();
    let t = tokio::task::spawn_blocking(move || build_tree(&dir, &marks))
        .await
        .map_err(anyhow::Error::from)?;
    Ok(Json(out(project.clone(), project, t)))
}

fn build_tree(dir: &Path, marks: &HashMap<String, char>) -> Node {
    let mut root = Node { dir: true, ..Default::default() };
    let mut count = 0;
    walk(dir, |p, is_dir| {
        let Ok(rel) = p.strip_prefix(dir) else { return true };
        let mut n = &mut root;
        for c in rel.components() {
            n = n.children.entry(c.as_os_str().to_string_lossy().to_string()).or_default();
        }
        n.dir = is_dir;
        count += 1;
        count < MAX_FILES
    });
    // Apply git marks; folders above a changed path carry M.
    for (path, mark) in marks {
        let parts: Vec<&str> = path.split('/').filter(|c| !c.is_empty()).collect();
        let mut n = &mut root;
        for (i, c) in parts.iter().enumerate() {
            if n.git.is_none() {
                n.git = Some('M');
            }
            let Some(child) = n.children.get_mut(*c) else { break }; // deleted or ignored
            if i + 1 == parts.len() {
                child.git = Some(*mark);
                break;
            }
            n = child;
        }
    }
    root
}

// --- find ------------------------------------------------------------------------------------

#[derive(Deserialize)]
struct FindQ {
    #[serde(default)]
    q: String,
    project: Option<String>,
    limit: Option<usize>,
}

async fn find(State(s): State<S>, Query(q): Query<FindQ>) -> ApiResult<Json<Value>> {
    let limit = q.limit.unwrap_or(50).clamp(1, 500);
    let s2 = s.clone();
    let project = q.project.filter(|p| !p.is_empty());
    if let Some(p) = &project {
        project_of(&s.ctx, p)?;
    }
    let items = tokio::task::spawn_blocking(move || {
        let mut hay: Vec<String> = Vec::new();
        match &project {
            Some(p) => {
                let dir = s2.ctx.cfg.root.join(p);
                hay.extend(project_files(&s2, p, &dir).iter().cloned());
            }
            None => {
                if let Ok(rd) = std::fs::read_dir(&s2.ctx.cfg.root) {
                    for e in rd.flatten() {
                        let name = e.file_name().to_string_lossy().to_string();
                        if let Some(dir) = s2.ctx.project_dir(&name) {
                            hay.push(name.clone());
                            hay.extend(project_files(&s2, &name, &dir).iter().cloned());
                        }
                    }
                }
            }
        }
        fuzzy(&q.q, &hay, limit)
    })
    .await
    .map_err(anyhow::Error::from)?;
    Ok(Json(json!({ "items": items })))
}

// --- grep: search inside files (ripgrep) ----------------------------------------------------

#[derive(Deserialize)]
struct GrepQ {
    #[serde(default)]
    q: String,
    project: Option<String>,
    limit: Option<usize>,
}

/// UTF-16 length of the first `bytes` bytes of `s` (columns on the wire are UTF-16).
fn utf16_at(s: &str, bytes: usize) -> usize {
    let mut b = bytes.min(s.len());
    while !s.is_char_boundary(b) {
        b -= 1;
    }
    s[..b].encode_utf16().count()
}

/// Matching lines for `q` in a project (or every project), like helide's `space /`: a regex with
/// smart case, or the literal text when it isn't a valid regex. Honors .gitignore and skips the
/// usual heavy folders. At most `limit` lines, 20 per file.
async fn grep(State(s): State<S>, Query(q): Query<GrepQ>) -> ApiResult<Json<Value>> {
    let query = q.q.trim().to_string();
    if query.is_empty() {
        return Ok(Json(json!({ "items": [], "truncated": false })));
    }
    let limit = q.limit.unwrap_or(200).clamp(1, 1000);
    let dir = match q.project.as_deref().filter(|p| !p.is_empty()) {
        Some(p) => project_of(&s.ctx, p)?,
        None => s.ctx.cfg.root.clone(),
    };
    let mut fixed = false;
    loop {
        let (items, truncated, regex_error) = run_rg(&s.ctx, &query, &dir, limit, fixed).await?;
        if regex_error && !fixed {
            fixed = true;
            continue;
        }
        return Ok(Json(json!({ "items": items, "truncated": truncated, "literal": fixed })));
    }
}

async fn run_rg(ctx: &Ctx, q: &str, dir: &Path, limit: usize, fixed: bool) -> ApiResult<(Vec<Value>, bool, bool)> {
    use tokio::io::AsyncBufReadExt;
    let mut cmd = tokio::process::Command::new("rg");
    cmd.args(["--json", "--smart-case", "--max-count", "20", "--max-columns", "400", "--max-filesize", "2M"]);
    for d in SKIP_DIRS {
        cmd.arg("--glob").arg(format!("!{d}"));
    }
    if fixed {
        cmd.arg("--fixed-strings");
    }
    cmd.arg("--").arg(q).arg(dir).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).kill_on_drop(true);
    let mut child = cmd.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            ApiErr(StatusCode::NOT_IMPLEMENTED, "search needs ripgrep (rg) on the server".into())
        } else {
            ApiErr(StatusCode::INTERNAL_SERVER_ERROR, format!("rg: {e}"))
        }
    })?;
    let mut lines = tokio::io::BufReader::new(child.stdout.take().unwrap()).lines();
    let mut items = Vec::new();
    let mut truncated = false;
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(8);
    loop {
        let next = tokio::time::timeout_at(deadline, lines.next_line()).await;
        let Ok(Ok(Some(line))) = next else {
            truncated |= next.is_err();
            break;
        };
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        if v["type"] != "match" {
            continue;
        }
        let d = &v["data"];
        let (Some(path), Some(text), Some(n)) = (d["path"]["text"].as_str(), d["lines"]["text"].as_str(), d["line_number"].as_u64()) else {
            continue; // not UTF-8: skip
        };
        let text = text.trim_end_matches(['\n', '\r']);
        let ranges: Vec<Value> = d["submatches"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|m| Some(json!([utf16_at(text, m["start"].as_u64()? as usize), utf16_at(text, m["end"].as_u64()? as usize)])))
                    .collect()
            })
            .unwrap_or_default();
        let col = ranges.first().and_then(|r| r[0].as_u64()).unwrap_or(0);
        items.push(json!({ "path": ctx.rel(Path::new(path)), "line": n.saturating_sub(1), "col": col, "text": text, "ranges": ranges }));
        if items.len() >= limit {
            truncated = true;
            break;
        }
    }
    let _ = child.start_kill();
    let out = child.wait_with_output().await.map_err(anyhow::Error::from)?;
    // exit 2 with nothing found: rg could not read the pattern as a regex
    let regex_error = items.is_empty() && out.status.code() == Some(2) && String::from_utf8_lossy(&out.stderr).contains("regex");
    Ok((items, truncated, regex_error))
}

// --- raw: a file's bytes, for image previews ---------------------------------------------------

#[derive(Deserialize)]
struct RawQ {
    path: String,
}

const RAW_MAX: u64 = 25 * 1024 * 1024;

async fn raw(State(s): State<S>, Query(q): Query<RawQ>) -> ApiResult<axum::response::Response> {
    use axum::response::IntoResponse;
    let p = safe(&s.ctx, &q.path, false)?;
    let meta = std::fs::metadata(&p).map_err(|_| ApiErr(StatusCode::NOT_FOUND, format!("{} not found", q.path)))?;
    if !meta.is_file() {
        return Err(bad(format!("{} is not a file", q.path)));
    }
    if meta.len() > RAW_MAX {
        return Err(bad(format!("{} is larger than 25 MB", q.path)));
    }
    let ext = p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "svg" => "image/svg+xml",
        _ => "application/octet-stream",
    };
    let bytes = tokio::fs::read(&p).await?;
    // a file's own content must never run as a page on hxgo's origin (an SVG can hold script)
    Ok((
        [
            (axum::http::header::CONTENT_TYPE, mime),
            (axum::http::header::CONTENT_SECURITY_POLICY, "default-src 'none'; img-src 'self' data:; style-src 'unsafe-inline'; sandbox"),
            (axum::http::header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (axum::http::header::CACHE_CONTROL, "no-store"),
        ],
        bytes,
    )
        .into_response())
}

// --- upload: files from the phone ------------------------------------------------------------

#[derive(Deserialize)]
struct UploadQ {
    name: String,
    /// Wire path of a folder in a project. Without it the file goes to `<data>/uploads`, for the
    /// agents: the reply's absolute `path` is what gets pasted into their prompt.
    to: Option<String>,
}

/// Uploads older than this are removed when the next one arrives.
const UPLOAD_KEEP: std::time::Duration = std::time::Duration::from_secs(7 * 24 * 3600);

async fn upload(State(s): State<S>, Query(q): Query<UploadQ>, body: axum::body::Bytes) -> ApiResult<Json<Value>> {
    // only the last part of whatever name the phone sends, and nothing hidden or odd
    let raw: String = q.name.rsplit(['/', '\\']).next().unwrap_or("").trim().trim_start_matches('.').chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') { c } else { '-' })
        .collect();
    // keep the extension when shortening a long name
    let base = match raw.rsplit_once('.') {
        Some((stem, ext)) if raw.len() > 64 && ext.len() < 10 => format!("{}.{ext}", &stem[..stem.len().min(63 - ext.len())]),
        _ => raw.chars().take(64).collect(),
    };
    let base = if base.is_empty() { "upload".to_string() } else { base };
    if !valid_name(&base) {
        return Err(bad(format!("{base:?} is not a usable file name")));
    }
    if body.is_empty() {
        return Err(bad("empty upload"));
    }
    match q.to.as_deref().filter(|t| !t.is_empty()) {
        Some(to) => {
            let dir = crate::util::folder(&s.ctx, to, true)?;
            // never overwrite: name.png, name-1.png, name-2.png…
            let (stem, ext) = match base.rsplit_once('.') {
                Some((a, b)) if !a.is_empty() => (a.to_string(), format!(".{b}")),
                _ => (base.clone(), String::new()),
            };
            let mut dest = dir.join(&base);
            let mut n = 1;
            while dest.exists() {
                dest = dir.join(format!("{stem}-{n}{ext}"));
                n += 1;
            }
            tokio::fs::write(&dest, &body).await?;
            let wire = s.ctx.rel(&dest);
            s.ctx.publish(Event::FsChanged { paths: vec![dest] });
            Ok(Json(json!({ "wire": wire, "size": body.len() })))
        }
        None => {
            let dir = crate::util::data_dir(&s.ctx).join("uploads");
            std::fs::create_dir_all(&dir)?;
            if let Ok(rd) = std::fs::read_dir(&dir) {
                for e in rd.flatten() {
                    let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > UPLOAD_KEEP);
                    if old {
                        let _ = std::fs::remove_file(e.path());
                    }
                }
            }
            let dest = dir.join(format!("{}-{base}", now_ms()));
            tokio::fs::write(&dest, &body).await?;
            Ok(Json(json!({ "path": dest.to_string_lossy(), "size": body.len() })))
        }
    }
}

/// Rank `hay` against `q` with nucleo (path-aware, smart case). `indices` are char positions.
pub fn fuzzy(q: &str, hay: &[String], limit: usize) -> Vec<Value> {
    use nucleo::{
        pattern::{CaseMatching, Normalization, Pattern},
        Config, Matcher, Utf32Str,
    };
    if q.trim().is_empty() {
        return hay.iter().take(limit).map(|p| json!({ "path": p, "score": 0, "indices": [] })).collect();
    }
    let mut m = Matcher::new(Config::DEFAULT.match_paths());
    let pat = Pattern::parse(q, CaseMatching::Smart, Normalization::Smart);
    let mut buf = Vec::new();
    let mut scored: Vec<(u32, usize)> = hay
        .iter()
        .enumerate()
        .filter_map(|(i, h)| pat.score(Utf32Str::new(h, &mut buf), &mut m).map(|sc| (sc, i)))
        .collect();
    // Best score first; shorter paths win ties.
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(hay[a.1].len().cmp(&hay[b.1].len())));
    scored
        .into_iter()
        .take(limit)
        .map(|(score, i)| {
            let mut idx = Vec::new();
            pat.indices(Utf32Str::new(&hay[i], &mut buf), &mut m, &mut idx);
            idx.sort_unstable();
            idx.dedup();
            json!({ "path": hay[i], "score": score, "indices": idx })
        })
        .collect()
}

// --- quick switcher --------------------------------------------------------------------------

#[derive(Deserialize)]
struct SwitchB {
    #[serde(default)]
    q: String,
    limit: Option<usize>,
    /// Items the client knows about: open buffers and commands, e.g.
    /// `{"kind":"buffer","label":"hxgo/src/main.rs"}`, `{"kind":"command","label":"git push","id":"git.push"}`.
    #[serde(default)]
    extra: Vec<Value>,
}

/// `POST /api/switch`: one fuzzy list over the client's buffers and commands plus every repo
/// and every file under the root. Ties go buffer > command > repo > file.
async fn switch(State(s): State<S>, Json(b): Json<SwitchB>) -> ApiResult<Json<Value>> {
    let limit = b.limit.unwrap_or(40).clamp(1, 200);
    let s2 = s.clone();
    let items = tokio::task::spawn_blocking(move || {
        // (kind rank, label, the item as returned)
        let mut all: Vec<(u8, String, Value)> = Vec::new();
        for e in b.extra.into_iter().take(2000) {
            let Some(label) = e.get("label").and_then(|l| l.as_str()).map(str::to_owned) else { continue };
            let rank = match e.get("kind").and_then(|k| k.as_str()) {
                Some("buffer") => 0,
                Some("command") => 1,
                _ => 2,
            };
            all.push((rank, label, e));
        }
        let open: std::collections::HashSet<String> =
            all.iter().filter(|a| a.0 == 0).map(|a| a.1.clone()).collect();
        if let Ok(rd) = std::fs::read_dir(&s2.ctx.cfg.root) {
            let mut names: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
            names.sort();
            for name in names {
                let Some(dir) = s2.ctx.project_dir(&name) else { continue };
                if dir.join(".git").exists() {
                    all.push((2, name.clone(), json!({ "kind": "repo", "label": name, "project": name })));
                }
                for f in project_files(&s2, &name, &dir).iter() {
                    if open.contains(f.as_str()) {
                        continue; // already listed as an open buffer
                    }
                    all.push((3, f.clone(), json!({ "kind": "file", "label": f, "path": f })));
                }
            }
        }
        let labels: Vec<String> = all.iter().map(|a| a.1.clone()).collect();
        let ranked = fuzzy(&b.q, &labels, usize::MAX);
        // fuzzy() returns label order for an empty query; map back by label position.
        let mut by_label: HashMap<&str, Vec<usize>> = HashMap::new();
        for (i, l) in labels.iter().enumerate() {
            by_label.entry(l.as_str()).or_default().push(i);
        }
        let mut used = vec![false; all.len()];
        let mut out: Vec<(u32, u8, Value)> = Vec::new();
        for r in ranked {
            let label = r["path"].as_str().unwrap_or_default();
            let Some(i) = by_label.get(label).and_then(|v| v.iter().copied().find(|&i| !used[i])) else { continue };
            used[i] = true;
            let mut item = all[i].2.clone();
            item["score"] = r["score"].clone();
            item["indices"] = r["indices"].clone();
            out.push((r["score"].as_u64().unwrap_or(0) as u32, all[i].0, item));
        }
        out.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        out.into_iter().take(limit).map(|o| o.2).collect::<Vec<_>>()
    })
    .await
    .map_err(anyhow::Error::from)?;
    Ok(Json(json!({ "items": items })))
}

// --- file ops --------------------------------------------------------------------------------

#[derive(Deserialize)]
struct PathB {
    path: String,
}
#[derive(Deserialize)]
struct RenameB {
    from: String,
    to: String,
}

fn changed(s: &S, paths: Vec<PathBuf>) -> Json<Value> {
    s.ctx.publish(Event::FsChanged { paths });
    Json(json!({ "ok": true }))
}

async fn new_file(State(s): State<S>, Json(b): Json<PathB>) -> ApiResult<Json<Value>> {
    let p = safe(&s.ctx, &b.path, true)?;
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::OpenOptions::new().write(true).create_new(true).open(&p)?;
    Ok(changed(&s, vec![p]))
}

async fn mkdir(State(s): State<S>, Json(b): Json<PathB>) -> ApiResult<Json<Value>> {
    let p = safe(&s.ctx, &b.path, true)?;
    std::fs::create_dir_all(&p)?;
    Ok(changed(&s, vec![p]))
}

async fn rename(State(s): State<S>, Json(b): Json<RenameB>) -> ApiResult<Json<Value>> {
    let from = safe(&s.ctx, &b.from, true)?;
    let to = safe(&s.ctx, &b.to, true)?;
    if !from.exists() {
        return Err(ApiErr(StatusCode::NOT_FOUND, format!("{} not found", b.from)));
    }
    // A case-only rename on Windows sees `to` as existing; allow that one.
    let case_only = from.to_string_lossy().eq_ignore_ascii_case(&to.to_string_lossy());
    if to.exists() && !case_only {
        return Err(ApiErr(StatusCode::CONFLICT, format!("{} already exists", b.to)));
    }
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::rename(&from, &to)?;
    Ok(changed(&s, vec![from, to]))
}

/// Never hard-deletes: moves the path into `<project>/.hxgo-trash/<time>-<name>`.
async fn delete(State(s): State<S>, Json(b): Json<PathB>) -> ApiResult<Json<Value>> {
    let p = safe(&s.ctx, &b.path, true)?;
    if !p.exists() {
        return Err(ApiErr(StatusCode::NOT_FOUND, format!("{} not found", b.path)));
    }
    let project = b.path.split(['/', '\\']).find(|c| !c.is_empty()).unwrap_or_default();
    let trash = s.ctx.cfg.root.join(project).join(TRASH);
    std::fs::create_dir_all(&trash)?;
    let _ = std::fs::write(trash.join(".gitignore"), "*\n");
    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let dest = trash.join(format!("{}-{name}", now_ms()));
    std::fs::rename(&p, &dest)?;
    Ok(changed(&s, vec![p]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_ranks_and_indices() {
        let hay: Vec<String> =
            ["notes-cli/src/main.rs", "notes-cli/Cargo.toml", "web/src/lib/maintain.js"].map(String::from).to_vec();
        let r = fuzzy("main", &hay, 10);
        assert_eq!(r[0]["path"], "notes-cli/src/main.rs");
        assert_eq!(r[0]["indices"], json!([14, 15, 16, 17]));
        assert!(r.iter().all(|v| v["path"] != "notes-cli/Cargo.toml"));
    }

    #[test]
    fn tree_marks_propagate() {
        let base = std::env::temp_dir().join(format!("hxgo-tree-{}", std::process::id()));
        std::fs::create_dir_all(base.join("src/deep")).unwrap();
        std::fs::create_dir_all(base.join("target/debug")).unwrap();
        std::fs::write(base.join("src/deep/a.rs"), "").unwrap();
        std::fs::write(base.join("README.md"), "").unwrap();
        std::fs::write(base.join(".gitignore"), "*.log\n").unwrap();
        std::fs::write(base.join("x.log"), "").unwrap();
        let marks = HashMap::from([("src/deep/a.rs".to_string(), 'A'), ("gone.rs".to_string(), 'D')]);
        let t = out("p".into(), "p".into(), build_tree(&base, &marks));
        let names: Vec<_> = t.children.as_ref().unwrap().iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["src", ".gitignore", "README.md"]); // dirs first, target and *.log hidden
        let src = &t.children.as_ref().unwrap()[0];
        assert_eq!(src.git.as_deref(), Some("M"));
        assert_eq!(src.children.as_ref().unwrap()[0].children.as_ref().unwrap()[0].git.as_deref(), Some("A"));
        assert_eq!(t.git.as_deref(), Some("M"));
        let _ = std::fs::remove_dir_all(&base);
    }
}
