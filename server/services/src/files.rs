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
