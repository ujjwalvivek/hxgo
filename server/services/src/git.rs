//! Git through the `git` CLI, run in the project folder.
use crate::{
    util::{ago, bad, quiet, ApiErr, ApiResult},
    S,
};
use anyhow::{anyhow, Context};
use axum::{
    extract::{Query, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use hxgo_common::{split_wire, Event};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::io::AsyncWriteExt;

pub fn routes() -> Router<S> {
    Router::new()
        .route("/api/git", get(status))
        .route("/api/repos", get(repos))
        .route("/api/git/stage", post(stage))
        .route("/api/git/unstage", post(unstage))
        .route("/api/git/discard", post(discard))
        .route("/api/git/hunks", get(hunks))
        .route("/api/git/hunk", post(hunk))
        .route("/api/git/branches", get(branches))
        .route("/api/git/checkout", post(checkout))
        .route("/api/git/stash", post(stash))
        .route("/api/git/show", get(show))
        .route("/api/git/undo", post(undo))
        .route("/api/git/blame", get(blame))
        .route("/api/git/commit", post(commit))
        .route("/api/git/push", post(push))
        .route("/api/git/fetch", post(fetch))
        .route("/api/git/pull", post(pull))
        .route("/api/git/diff", get(diff))
}

pub struct Out {
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
}
impl Out {
    fn text(&self) -> String {
        let mut s = self.stdout.trim_end().to_string();
        if !self.stderr.trim().is_empty() {
            if !s.is_empty() {
                s.push('\n');
            }
            s.push_str(self.stderr.trim_end());
        }
        s
    }
}

/// Run git in `dir`. Never prompts (no terminal, no credential UI); network ops get 2 minutes.
pub async fn run(dir: &Path, args: &[&str], stdin: Option<&str>) -> anyhow::Result<Out> {
    let network = matches!(args.first(), Some(&"push" | &"fetch" | &"pull"));
    let mut cmd = tokio::process::Command::new("git");
    cmd.arg("-c").arg("core.quotepath=off").arg("-c").arg("color.ui=false").args(args);
    cmd.current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("LC_ALL", "C")
        .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    quiet(&mut cmd);
    let mut child = cmd.spawn().context("could not run git (is it installed and on PATH?)")?;
    if let (Some(input), Some(mut w)) = (stdin, child.stdin.take()) {
        w.write_all(input.as_bytes()).await?;
    }
    let limit = Duration::from_secs(if network { 120 } else { 30 });
    let o = tokio::time::timeout(limit, child.wait_with_output())
        .await
        .map_err(|_| anyhow!("git {} timed out", args.first().unwrap_or(&"")))??;
    Ok(Out {
        ok: o.status.success(),
        stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
    })
}

/// Run and turn a failure into an error carrying git's output.
async fn must(dir: &Path, args: &[&str], stdin: Option<&str>) -> ApiResult<Out> {
    let o = run(dir, args, stdin).await?;
    if o.ok {
        Ok(o)
    } else {
        Err(ApiErr(StatusCode::UNPROCESSABLE_ENTITY, o.text()))
    }
}

pub async fn init(dir: &Path) -> ApiResult<()> {
    must(dir, &["init", "-q", "-b", "main"], None).await.map(|_| ())
}

fn project(s: &S, name: &str) -> ApiResult<PathBuf> {
    let dir = s.ctx.project_dir(name).ok_or_else(|| ApiErr(StatusCode::NOT_FOUND, format!("no project {name:?}")))?;
    if !dir.join(".git").exists() {
        return Err(bad(format!("{name} is not a git repository")));
    }
    Ok(dir)
}

/// Validate project-relative paths from the client (no `..`, no absolute, no device names).
fn rel_paths(paths: &[String]) -> ApiResult<Vec<String>> {
    if paths.is_empty() {
        return Err(bad("no paths"));
    }
    paths
        .iter()
        .map(|p| {
            if p == "." {
                return Ok(".".to_string());
            }
            split_wire(p).map(|parts| parts.join("/")).map_err(bad)
        })
        .collect()
}

async fn has_head(dir: &Path) -> bool {
    run(dir, &["rev-parse", "-q", "--verify", "HEAD"], None).await.map(|o| o.ok).unwrap_or(false)
}

// --- status ----------------------------------------------------------------------------------

#[derive(Default, Debug, PartialEq)]
pub struct Entry {
    pub path: String,
    pub status: char,
    pub staged: bool,
    pub unstaged: bool,
}

#[derive(Default, Debug)]
pub struct Status {
    pub branch: String,
    pub upstream: Option<String>,
    pub ahead: i64,
    pub behind: i64,
    pub files: Vec<Entry>,
}

fn letter(x: char, y: char) -> char {
    match (x, y) {
        ('D', _) | (_, 'D') => 'D',
        ('A', _) => 'A',
        _ => 'M',
    }
}

/// Parse `git status --porcelain=v2 --branch -z --untracked-files=all`.
pub fn parse_status(raw: &str) -> Status {
    let mut st = Status::default();
    let mut it = raw.split('\0');
    while let Some(rec) = it.next() {
        if let Some(h) = rec.strip_prefix("# ") {
            let (k, v) = h.split_once(' ').unwrap_or((h, ""));
            match k {
                "branch.head" => st.branch = if v == "(detached)" { "HEAD".into() } else { v.into() },
                "branch.upstream" => st.upstream = Some(v.into()),
                "branch.ab" => {
                    for n in v.split(' ') {
                        if let Some(a) = n.strip_prefix('+') {
                            st.ahead = a.parse().unwrap_or(0);
                        } else if let Some(b) = n.strip_prefix('-') {
                            st.behind = b.parse().unwrap_or(0);
                        }
                    }
                }
                _ => {}
            }
            continue;
        }
        let mut f = rec.splitn(2, ' ');
        let kind = f.next().unwrap_or("");
        let rest = f.next().unwrap_or("");
        match kind {
            "1" | "2" | "u" => {
                let n = match kind {
                    "1" => 8,
                    "2" => 9,
                    _ => 10,
                };
                let parts: Vec<&str> = rest.splitn(n, ' ').collect();
                let xy: Vec<char> = parts.first().unwrap_or(&"..").chars().collect();
                let (x, y) = (xy.first().copied().unwrap_or('.'), xy.get(1).copied().unwrap_or('.'));
                let path = parts.last().unwrap_or(&"").to_string();
                if kind == "2" {
                    it.next(); // original path of the rename
                }
                let status = if kind == "u" { 'C' } else { letter(x, y) };
                st.files.push(Entry { path, status, staged: kind != "u" && x != '.', unstaged: kind == "u" || y != '.' });
            }
            "?" => st.files.push(Entry { path: rest.into(), status: 'A', staged: false, unstaged: true }),
            _ => {}
        }
    }
    st
}

pub async fn read_status(dir: &Path) -> anyhow::Result<Status> {
    let o = run(dir, &["status", "--porcelain=v2", "--branch", "-z", "--untracked-files=all"], None).await?;
    if !o.ok {
        return Err(anyhow!(o.text()));
    }
    Ok(parse_status(&o.stdout))
}

/// path (project-relative) -> M/A/D/C, for the file tree. Empty when not a repo.
pub async fn status_marks(dir: &Path) -> anyhow::Result<HashMap<String, char>> {
    if !dir.join(".git").exists() {
        return Ok(HashMap::new());
    }
    Ok(read_status(dir).await?.files.into_iter().map(|e| (e.path, e.status)).collect())
}

/// Parse `git diff --numstat -z`, adding into `acc`.
pub fn parse_numstat(raw: &str, acc: &mut HashMap<String, (u64, u64)>) {
    let mut it = raw.split('\0');
    while let Some(rec) = it.next() {
        let mut f = rec.splitn(3, '\t');
        let (Some(a), Some(d), Some(p)) = (f.next(), f.next(), f.next()) else { continue };
        let path = if p.is_empty() {
            it.next(); // rename: old path, then new path
            it.next().unwrap_or("").to_string()
        } else {
            p.to_string()
        };
        let e = acc.entry(path).or_default();
        e.0 += a.parse::<u64>().unwrap_or(0);
        e.1 += d.parse::<u64>().unwrap_or(0);
    }
}

fn count_lines(p: &Path) -> u64 {
    match std::fs::metadata(p) {
        Ok(m) if m.len() <= 2_000_000 => std::fs::read(p)
            .ok()
            .filter(|b| !b.contains(&0))
            .map(|b| b.iter().filter(|&&c| c == b'\n').count() as u64 + u64::from(!b.is_empty() && !b.ends_with(b"\n")))
            .unwrap_or(0),
        _ => 0,
    }
}

#[derive(Deserialize)]
struct ProjectQ {
    project: String,
}

async fn status(State(s): State<S>, Query(q): Query<ProjectQ>) -> ApiResult<Json<Value>> {
    let dir = project(&s, &q.project)?;
    let st = read_status(&dir).await?;
    let head = has_head(&dir).await;

    let mut counts = HashMap::new();
    if head {
        let o = run(&dir, &["diff", "--numstat", "-z", "HEAD"], None).await?;
        parse_numstat(&o.stdout, &mut counts);
    } else {
        for args in [&["diff", "--numstat", "-z"][..], &["diff", "--cached", "--numstat", "-z"][..]] {
            let o = run(&dir, args, None).await?;
            parse_numstat(&o.stdout, &mut counts);
        }
    }

    let files: Vec<Value> = st
        .files
        .iter()
        .map(|e| {
            let (add, del) = match counts.get(&e.path) {
                Some(c) => *c,
                None if e.status == 'A' && !e.staged => (count_lines(&dir.join(&e.path)), 0),
                None => (0, 0),
            };
            json!({ "path": e.path, "status": e.status.to_string(), "staged": e.staged,
                    "unstaged": e.unstaged, "add": add, "del": del })
        })
        .collect();

    let mut log = Vec::new();
    if head {
        let o = run(&dir, &["log", "-10", "--format=%h%x1f%s%x1f%ct%x1e"], None).await?;
        for rec in o.stdout.split('\u{1e}') {
            let f: Vec<&str> = rec.trim().split('\u{1f}').collect();
            if f.len() == 3 {
                log.push(json!({ "hash": f[0], "subject": f[1], "when": ago(f[2].parse().unwrap_or(0)) }));
            }
        }
    }
    let mut stashes = Vec::new();
    let o = run(&dir, &["stash", "list", "--format=%gd%x1f%s"], None).await?;
    for l in o.stdout.lines() {
        if let Some((r, subject)) = l.split_once('\u{1f}') {
            stashes.push(json!({ "ref": r, "subject": subject }));
        }
    }
    Ok(Json(json!({ "branch": st.branch, "upstream": st.upstream, "ahead": st.ahead,
                    "behind": st.behind, "files": files, "log": log, "stashes": stashes })))
}

/// Git repos among the projects (depth 1 under the root), for the Git panel's repo picker.
/// Most recently touched first.
async fn repos(State(s): State<S>) -> ApiResult<Json<Value>> {
    let root = s.ctx.cfg.root.clone();
    let mut dirs: Vec<(String, PathBuf, u64)> = Vec::new();
    for e in std::fs::read_dir(&root)?.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if let Some(dir) = s.ctx.project_dir(&name) {
            if dir.join(".git").exists() {
                let m = std::fs::metadata(&dir)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0);
                dirs.push((name, dir, m));
            }
        }
    }
    dirs.sort_by_key(|d| std::cmp::Reverse(d.2));
    let stats = futures_util::future::join_all(dirs.iter().map(|(_, d, _)| read_status(d))).await;
    let repos: Vec<Value> = dirs
        .iter()
        .zip(stats)
        .map(|((name, _, m), st)| match st {
            Ok(st) => json!({ "name": name, "branch": st.branch, "upstream": st.upstream, "ahead": st.ahead,
                              "behind": st.behind, "changes": st.files.len(), "modified": m }),
            Err(e) => json!({ "name": name, "branch": null, "upstream": null, "ahead": 0, "behind": 0,
                              "changes": 0, "modified": m, "error": e.to_string() }),
        })
        .collect();
    Ok(Json(json!({ "root": root.to_string_lossy(), "repos": repos })))
}

// --- mutations -------------------------------------------------------------------------------

#[derive(Deserialize)]
struct PathsB {
    project: String,
    paths: Vec<String>,
}
#[derive(Deserialize)]
struct CommitB {
    project: String,
    #[serde(default)]
    message: String,
    /// Fold the staged changes (and the message, if one is given) into the last commit.
    #[serde(default)]
    amend: bool,
}
#[derive(Deserialize)]
struct ProjectB {
    project: String,
}

fn done(s: &S, project: &str, v: Value) -> Json<Value> {
    s.ctx.publish(Event::GitChanged { project: project.to_string() });
    Json(v)
}

async fn stage(State(s): State<S>, Json(b): Json<PathsB>) -> ApiResult<Json<Value>> {
    let dir = project(&s, &b.project)?;
    let paths = rel_paths(&b.paths)?;
    let mut args = vec!["add", "-A", "--"];
    args.extend(paths.iter().map(String::as_str));
    must(&dir, &args, None).await?;
    Ok(done(&s, &b.project, json!({ "ok": true })))
}

async fn unstage(State(s): State<S>, Json(b): Json<PathsB>) -> ApiResult<Json<Value>> {
    let dir = project(&s, &b.project)?;
    let paths = rel_paths(&b.paths)?;
    let mut args = if has_head(&dir).await { vec!["reset", "-q", "HEAD", "--"] } else { vec!["rm", "-q", "-r", "--cached", "--"] };
    args.extend(paths.iter().map(String::as_str));
    must(&dir, &args, None).await?;
    Ok(done(&s, &b.project, json!({ "ok": true })))
}

/// Throw away a file's changes, staged and unstaged: back to HEAD, or gone if HEAD doesn't have it.
/// Never loses work outright: the current file is copied into `<project>/.hxgo-trash/` first.
async fn discard(State(s): State<S>, Json(b): Json<PathsB>) -> ApiResult<Json<Value>> {
    let dir = project(&s, &b.project)?;
    let paths = rel_paths(&b.paths)?;
    if paths.iter().any(|p| p == ".") {
        return Err(bad("discard takes files, not the whole repository"));
    }
    let head = has_head(&dir).await;
    let trash = dir.join(hxgo_common::TRASH);
    for rel in &paths {
        let file = dir.join(rel);
        if file.is_file() {
            std::fs::create_dir_all(&trash)?;
            let _ = std::fs::write(trash.join(".gitignore"), "*\n");
            let name = file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            std::fs::copy(&file, trash.join(format!("{}-{name}", crate::util::now_ms())))?;
        }
        let spec = format!("HEAD:{rel}");
        let in_head = head && run(&dir, &["cat-file", "-e", &spec], None).await.map(|o| o.ok).unwrap_or(false);
        if in_head {
            must(&dir, &["restore", "--source=HEAD", "--staged", "--worktree", "--", rel], None).await?;
        } else {
            // new: drop it from the index if it's there, then from the working tree (the copy is in the trash)
            let _ = run(&dir, &["rm", "-q", "--cached", "--ignore-unmatch", "--", rel], None).await;
            if file.is_file() {
                std::fs::remove_file(&file)?;
            }
        }
    }
    Ok(done(&s, &b.project, json!({ "ok": true })))
}

async fn commit(State(s): State<S>, Json(b): Json<CommitB>) -> ApiResult<Json<Value>> {
    let dir = project(&s, &b.project)?;
    if b.amend {
        if b.message.trim().is_empty() {
            must(&dir, &["commit", "-q", "--amend", "--no-edit"], None).await?;
        } else {
            must(&dir, &["commit", "-q", "--amend", "-F", "-"], Some(&b.message)).await?;
        }
        let h = must(&dir, &["rev-parse", "--short", "HEAD"], None).await?;
        return Ok(done(&s, &b.project, json!({ "hash": h.stdout.trim() })));
    }
    if b.message.trim().is_empty() {
        return Err(bad("empty commit message"));
    }
    must(&dir, &["commit", "-q", "-F", "-"], Some(&b.message)).await?;
    let h = must(&dir, &["rev-parse", "--short", "HEAD"], None).await?;
    Ok(done(&s, &b.project, json!({ "hash": h.stdout.trim() })))
}

async fn remote_op(s: &S, project_name: &str, args: &[&str]) -> ApiResult<Json<Value>> {
    let dir = project(s, project_name)?;
    let o = must(&dir, args, None).await?;
    Ok(done(s, project_name, json!({ "ok": true, "output": o.text() })))
}

async fn push(State(s): State<S>, Json(b): Json<ProjectB>) -> ApiResult<Json<Value>> {
    let dir = project(&s, &b.project)?;
    let st = read_status(&dir).await?;
    if st.upstream.is_some() {
        remote_op(&s, &b.project, &["push"]).await
    } else {
        // First push of a branch: set its upstream on origin.
        remote_op(&s, &b.project, &["push", "-u", "origin", "HEAD"]).await
    }
}
async fn fetch(State(s): State<S>, Json(b): Json<ProjectB>) -> ApiResult<Json<Value>> {
    remote_op(&s, &b.project, &["fetch", "--prune"]).await
}
async fn pull(State(s): State<S>, Json(b): Json<ProjectB>) -> ApiResult<Json<Value>> {
    remote_op(&s, &b.project, &["pull", "--ff-only"]).await
}

#[derive(Deserialize)]
struct DiffQ {
    project: String,
    path: String,
}

async fn diff(State(s): State<S>, Query(q): Query<DiffQ>) -> ApiResult<Json<Value>> {
    let dir = project(&s, &q.project)?;
    let path = rel_paths(std::slice::from_ref(&q.path))?.remove(0);
    let o = if has_head(&dir).await {
        run(&dir, &["diff", "HEAD", "--", &path], None).await?
    } else {
        run(&dir, &["diff", "--cached", "--", &path], None).await?
    };
    let mut text = o.stdout;
    if text.is_empty() {
        // Untracked: diff against nothing (exit 1 means "differs", which is fine).
        let tracked = run(&dir, &["ls-files", "--error-unmatch", "--", &path], None).await?.ok;
        if !tracked && dir.join(&path).is_file() {
            let n = run(&dir, &["diff", "--no-index", "--", "/dev/null", &path], None).await?;
            text = n.stdout;
        }
    }
    Ok(Json(json!({ "diff": text })))
}

// --- hunks, like helide's git panel ------------------------------------------------------------

/// A unified diff cut into hunks; each carries the file header so `git apply` takes it on its own.
pub fn split_hunks(diff: &str) -> Vec<Value> {
    let mut header = String::new();
    let mut out = Vec::new();
    let mut cur: Option<(String, Vec<String>)> = None;
    let flush = |cur: &mut Option<(String, Vec<String>)>, header: &str, out: &mut Vec<Value>| {
        if let Some((h, lines)) = cur.take() {
            let mut patch = String::from(header);
            patch.push_str(&h);
            patch.push('\n');
            for l in &lines {
                patch.push_str(l);
                patch.push('\n');
            }
            out.push(json!({ "header": h, "lines": lines, "patch": patch }));
        }
    };
    for line in diff.lines() {
        if line.starts_with("diff --git ") {
            flush(&mut cur, &header, &mut out);
            header.clear();
        }
        if line.starts_with("@@") {
            flush(&mut cur, &header, &mut out);
            cur = Some((line.to_string(), Vec::new()));
        } else if let Some((_, lines)) = cur.as_mut() {
            lines.push(line.to_string());
        } else {
            header.push_str(line);
            header.push('\n');
        }
    }
    flush(&mut cur, &header, &mut out);
    out
}

async fn hunks(State(s): State<S>, Query(q): Query<DiffQ>) -> ApiResult<Json<Value>> {
    let dir = project(&s, &q.project)?;
    let path = rel_paths(std::slice::from_ref(&q.path))?.remove(0);
    let unstaged = run(&dir, &["diff", "-U3", "--no-ext-diff", "--", &path], None).await?.stdout;
    let staged = run(&dir, &["diff", "--cached", "-U3", "--no-ext-diff", "--", &path], None).await?.stdout;
    Ok(Json(json!({ "unstaged": split_hunks(&unstaged), "staged": split_hunks(&staged) })))
}

#[derive(Deserialize)]
struct HunkB {
    project: String,
    patch: String,
    /// "stage" or "unstage"
    action: String,
}

async fn hunk(State(s): State<S>, Json(b): Json<HunkB>) -> ApiResult<Json<Value>> {
    let dir = project(&s, &b.project)?;
    if !b.patch.starts_with("diff --git ") || !b.patch.contains("\n@@") {
        return Err(bad("not a hunk from /api/git/hunks"));
    }
    let args: &[&str] = match b.action.as_str() {
        "stage" => &["apply", "--cached", "--whitespace=nowarn", "-"],
        "unstage" => &["apply", "--cached", "-R", "--whitespace=nowarn", "-"],
        a => return Err(bad(format!("unknown hunk action {a:?} (stage | unstage)"))),
    };
    must(&dir, args, Some(&b.patch)).await?;
    Ok(done(&s, &b.project, json!({ "ok": true })))
}

// --- branches and stash ------------------------------------------------------------------------

/// Local branches, most recent first, then remote branches that have no local branch yet.
async fn branches(State(s): State<S>, Query(q): Query<ProjectQ>) -> ApiResult<Json<Value>> {
    let dir = project(&s, &q.project)?;
    let st = read_status(&dir).await?;
    let o = run(&dir, &["for-each-ref", "--sort=-committerdate", "--format=%(refname)%1f%(upstream:short)%1f%(committerdate:unix)", "refs/heads", "refs/remotes"], None).await?;
    let mut local = Vec::new();
    let mut remote = Vec::new();
    let mut names = std::collections::HashSet::new();
    for l in o.stdout.lines() {
        let f: Vec<&str> = l.split('\u{1f}').collect();
        if f.len() != 3 {
            continue;
        }
        let when = ago(f[2].parse().unwrap_or(0));
        if let Some(n) = f[0].strip_prefix("refs/heads/") {
            names.insert(n.to_string());
            local.push(json!({ "name": n, "upstream": (!f[1].is_empty()).then_some(f[1]), "when": when, "current": n == st.branch }));
        } else if let Some(n) = f[0].strip_prefix("refs/remotes/") {
            if !n.ends_with("/HEAD") {
                remote.push((n.to_string(), when));
            }
        }
    }
    // a remote branch is offered only when no local branch has its short name
    let remote: Vec<Value> = remote
        .into_iter()
        .filter(|(n, _)| !names.contains(n.split_once('/').map(|x| x.1).unwrap_or(n)))
        .map(|(n, when)| json!({ "name": n, "when": when, "remote": true }))
        .collect();
    Ok(Json(json!({ "current": st.branch, "local": local, "remote": remote })))
}

#[derive(Deserialize)]
struct CheckoutB {
    project: String,
    branch: String,
    #[serde(default)]
    create: bool,
}

/// Switch branches (a remote one becomes a local branch tracking it), or create one from here.
/// git refuses when uncommitted changes would be overwritten; that comes back as the error.
async fn checkout(State(s): State<S>, Json(b): Json<CheckoutB>) -> ApiResult<Json<Value>> {
    let dir = project(&s, &b.project)?;
    let name = b.branch.trim();
    if name.is_empty() || name.starts_with('-') {
        return Err(bad("branch name"));
    }
    if b.create {
        must(&dir, &["check-ref-format", "--branch", name], None).await.map_err(|_| bad(format!("{name:?} is not a valid branch name")))?;
        must(&dir, &["switch", "-c", name], None).await?;
    } else if let Some((_, short)) = name.split_once('/').filter(|_| !dir.join(".git/refs/heads").join(name).exists()) {
        // origin/feature -> a local "feature" tracking it
        let o = run(&dir, &["show-ref", "--verify", "--quiet", &format!("refs/remotes/{name}")], None).await?;
        if o.ok {
            must(&dir, &["switch", "-c", short, "--track", name], None).await?;
        } else {
            must(&dir, &["switch", name], None).await?;
        }
    } else {
        must(&dir, &["switch", name], None).await?;
    }
    s.ctx.publish(Event::FsChanged { paths: vec![dir.clone()] });
    Ok(done(&s, &b.project, json!({ "ok": true })))
}

#[derive(Deserialize)]
struct StashB {
    project: String,
    /// "push" (everything, untracked included) or "pop" (the latest)
    action: String,
    message: Option<String>,
}

async fn stash(State(s): State<S>, Json(b): Json<StashB>) -> ApiResult<Json<Value>> {
    let dir = project(&s, &b.project)?;
    match b.action.as_str() {
        "push" => {
            let msg = b.message.as_deref().map(str::trim).filter(|m| !m.is_empty()).unwrap_or("hxgo");
            must(&dir, &["stash", "push", "-u", "-m", msg], None).await?;
        }
        "pop" => {
            must(&dir, &["stash", "pop"], None).await?;
        }
        a => return Err(bad(format!("unknown stash action {a:?} (push | pop)"))),
    }
    s.ctx.publish(Event::FsChanged { paths: vec![dir.clone()] });
    Ok(done(&s, &b.project, json!({ "ok": true })))
}

/// Undo the last commit, keeping its changes staged (`reset --soft HEAD~1`). Refused once it is
/// pushed (it is on the upstream) and for a repository's first commit.
async fn undo(State(s): State<S>, Json(b): Json<ProjectB>) -> ApiResult<Json<Value>> {
    let dir = project(&s, &b.project)?;
    if !run(&dir, &["rev-parse", "-q", "--verify", "HEAD~1"], None).await?.ok {
        return Err(bad("the first commit can't be undone here"));
    }
    let st = read_status(&dir).await?;
    if st.upstream.is_some() && st.ahead == 0 {
        return Err(bad("the last commit is already pushed: undo it with a new commit instead"));
    }
    let subject = must(&dir, &["log", "-1", "--format=%s"], None).await?.stdout.trim().to_string();
    must(&dir, &["reset", "-q", "--soft", "HEAD~1"], None).await?;
    Ok(done(&s, &b.project, json!({ "ok": true, "subject": subject })))
}

#[derive(Deserialize)]
struct BlameQ {
    project: String,
    path: String,
    /// 1-based
    line: usize,
}

/// Who last changed one line: for the status bar's blame line. `null` when the line isn't
/// committed yet or the file isn't tracked.
async fn blame(State(s): State<S>, Query(q): Query<BlameQ>) -> ApiResult<Json<Value>> {
    let dir = project(&s, &q.project)?;
    let path = rel_paths(std::slice::from_ref(&q.path))?.remove(0);
    let range = format!("{},{}", q.line.max(1), q.line.max(1));
    let o = run(&dir, &["blame", "--porcelain", "-L", &range, "--", &path], None).await?;
    if !o.ok {
        return Ok(Json(json!({ "blame": null })));
    }
    let mut it = o.stdout.lines();
    let hash = it.next().and_then(|l| l.split(' ').next()).unwrap_or("").to_string();
    if hash.is_empty() || hash.chars().all(|c| c == '0') {
        return Ok(Json(json!({ "blame": null })));
    }
    let (mut author, mut time, mut summary) = (String::new(), 0u64, String::new());
    for l in it {
        if let Some(v) = l.strip_prefix("author ") {
            author = v.to_string();
        } else if let Some(v) = l.strip_prefix("author-time ") {
            time = v.parse().unwrap_or(0);
        } else if let Some(v) = l.strip_prefix("summary ") {
            summary = v.to_string();
        }
    }
    Ok(Json(json!({ "blame": { "hash": &hash[..hash.len().min(12)], "author": author, "when": ago(time), "summary": summary } })))
}

// --- one commit ----------------------------------------------------------------------------

#[derive(Deserialize)]
struct ShowQ {
    project: String,
    hash: String,
    /// With a path: that file's diff in the commit. Without: the commit's message and files.
    path: Option<String>,
}

async fn show(State(s): State<S>, Query(q): Query<ShowQ>) -> ApiResult<Json<Value>> {
    let dir = project(&s, &q.project)?;
    if !(4..=40).contains(&q.hash.len()) || !q.hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(bad("hash: 4 to 40 hex digits"));
    }
    if let Some(path) = q.path.as_deref().filter(|p| !p.is_empty()) {
        let path = rel_paths(&[path.to_string()])?.remove(0);
        let o = must(&dir, &["show", "--format=", "--no-ext-diff", &q.hash, "--", &path], None).await?;
        return Ok(Json(json!({ "diff": o.stdout })));
    }
    let o = must(&dir, &["show", "-s", "--format=%H%x1f%an%x1f%ct%x1f%s%x1f%b", &q.hash], None).await?;
    let f: Vec<&str> = o.stdout.splitn(5, '\u{1f}').collect();
    if f.len() < 5 {
        return Err(bad("unexpected git show output"));
    }
    // first parent only for merges, so a merge lists what it brought in
    let stat = must(&dir, &["show", "--format=", "--numstat", "-M", "--first-parent", "-m", &q.hash], None).await?;
    let names = must(&dir, &["show", "--format=", "--name-status", "-M", "--first-parent", "-m", &q.hash], None).await?;
    let status: HashMap<String, String> = names
        .stdout
        .lines()
        .filter_map(|l| {
            let mut it = l.split('\t');
            let st = it.next()?.chars().next()?.to_string();
            let path = it.last()?.to_string();
            Some((path, st))
        })
        .collect();
    let files: Vec<Value> = stat
        .stdout
        .lines()
        .filter_map(|l| {
            let mut it = l.splitn(3, '\t');
            let (a, d, p) = (it.next()?, it.next()?, it.next()?);
            // a rename is "old => new" or "dir/{old => new}"; keep the new path
            let path = if let (Some(open), Some(close)) = (p.find('{'), p.find('}')) {
                let inner = &p[open + 1..close];
                let new = inner.split(" => ").last().unwrap_or(inner);
                format!("{}{}{}", &p[..open], new, &p[close + 1..]).replace("//", "/")
            } else {
                p.split(" => ").last().unwrap_or(p).to_string()
            };
            let st = status.get(&path).cloned().unwrap_or_else(|| "M".into());
            Some(json!({ "path": path, "status": st, "add": a.parse::<u64>().ok(), "del": d.parse::<u64>().ok() }))
        })
        .collect();
    Ok(Json(json!({
        "hash": f[0], "author": f[1], "when": ago(f[2].trim().parse().unwrap_or(0)),
        "subject": f[3], "body": f[4].trim(), "files": files,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hunks_carry_the_file_header() {
        let d = "diff --git a/x b/x\nindex 1..2 100644\n--- a/x\n+++ b/x\n@@ -1,2 +1,2 @@\n-a\n+A\n b\n@@ -9 +9 @@\n-z\n+Z\n";
        let h = split_hunks(d);
        assert_eq!(h.len(), 2);
        assert_eq!(h[1]["header"], "@@ -9 +9 @@");
        assert_eq!(h[1]["patch"], "diff --git a/x b/x\nindex 1..2 100644\n--- a/x\n+++ b/x\n@@ -9 +9 @@\n-z\n+Z\n");
    }

    #[test]
    fn porcelain_v2() {
        let raw = "# branch.oid abc\0# branch.head main\0# branch.upstream origin/main\0# branch.ab +2 -1\0\
1 .M N... 100644 100644 100644 aaa bbb src/main.rs\0\
1 A. N... 000000 100644 100644 000 ccc src/new file.rs\0\
2 R. N... 100644 100644 100644 ddd ddd R100 src/b.rs\0src/a.rs\0\
u UU N... 100644 100644 100644 100644 e f g conflict.rs\0\
? notes.txt\0";
        let st = parse_status(raw);
        assert_eq!((st.branch.as_str(), st.upstream.as_deref(), st.ahead, st.behind), ("main", Some("origin/main"), 2, 1));
        let f: Vec<(&str, char, bool, bool)> = st.files.iter().map(|e| (e.path.as_str(), e.status, e.staged, e.unstaged)).collect();
        assert_eq!(
            f,
            [
                ("src/main.rs", 'M', false, true),
                ("src/new file.rs", 'A', true, false),
                ("src/b.rs", 'M', true, false),
                ("conflict.rs", 'C', false, true),
                ("notes.txt", 'A', false, true),
            ]
        );
    }

    #[test]
    fn numstat() {
        let mut acc = HashMap::new();
        parse_numstat("6\t1\tsrc/main.rs\0-\t-\timg.png\x003\t0\t\0old.rs\0new.rs\0", &mut acc);
        assert_eq!(acc["src/main.rs"], (6, 1));
        assert_eq!(acc["img.png"], (0, 0));
        assert_eq!(acc["new.rs"], (3, 0));
    }

    #[tokio::test]
    async fn real_repo_roundtrip() {
        if std::process::Command::new("git").arg("--version").output().is_err() {
            return;
        }
        let d = std::env::temp_dir().join(format!("hxgo-git-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        init(&d).await.unwrap();
        run(&d, &["config", "user.email", "t@example.com"], None).await.unwrap();
        run(&d, &["config", "user.name", "t"], None).await.unwrap();
        std::fs::write(d.join("a.txt"), "one\ntwo\n").unwrap();
        let st = read_status(&d).await.unwrap();
        assert_eq!(st.branch, "main");
        assert_eq!(st.files[0].status, 'A');
        assert_eq!(count_lines(&d.join("a.txt")), 2);
        must(&d, &["add", "-A", "--", "a.txt"], None).await.unwrap();
        must(&d, &["commit", "-q", "-F", "-"], Some("first\n\nbody")).await.unwrap();
        assert!(read_status(&d).await.unwrap().files.is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }
}
