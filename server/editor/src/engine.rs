//! The editor state machine: documents, selections, history and Helix commands, built on
//! helix-core. No I/O to the client here; `lib.rs` drives it and `frame.rs` renders it.
use helix_core::{
    auto_pairs::{self, AutoPairs},
    comment,
    doc_formatter::TextFormat,
    graphemes::{self, next_grapheme_boundary, prev_grapheme_boundary},
    history::{History, State},
    indent::{self, IndentStyle},
    line_ending::{auto_detect_line_ending, get_line_ending_of_str, line_end_char_index},
    match_brackets,
    movement::{self, Direction, Movement},
    object,
    syntax::{config::IndentationHeuristic, Loader},
    text_annotations::TextAnnotations,
    textobject::{self, TextObject},
    ChangeSet, Language, LineEnding, Range, Rope, RopeSlice, Selection, SmallVec, Syntax, Tendril,
    Transaction,
};
use helix_stdx::rope::{self as srope, RopeSliceExt};
use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, SystemTime};

use crate::gitdiff::{self, LineDiff};
use crate::lsp;
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Insert,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Info,
    Warn,
    Error,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Info => "info",
            Level::Warn => "warn",
            Level::Error => "error",
        }
    }
}

pub struct Doc {
    pub id: u64,
    /// Absolute path, None for a scratch buffer.
    pub path: Option<PathBuf>,
    pub text: Rope,
    pub sel: Selection,
    history: History,
    /// Changes since the last history commit (insert mode accumulates here).
    changes: ChangeSet,
    old_state: Option<State>,
    saved_revision: usize,
    /// Bumped on every text change; lets the client drop stale frames.
    pub rev: u64,
    pub syntax: Option<Syntax>,
    pub language: Option<Language>,
    pub line_ending: LineEnding,
    pub indent_style: IndentStyle,
    pub tab_width: usize,
    /// First visible doc line.
    pub top: usize,
    object_sels: Vec<Selection>,
    restore_cursor: bool,
    /// Git HEAD diff marks per line (index = line), recomputed lazily.
    pub diff: Vec<Option<LineDiff>>,
    diff_base: Option<Option<String>>,
    pub diff_dirty: Option<Instant>,
    /// mtime of the file the last time we read or wrote it.
    pub disk_mtime: Option<SystemTime>,
    /// Language servers this buffer is synced with.
    pub lsp: Vec<lsp::Attach>,
    /// Set when the language has servers but none runs (not installed, or failed to start).
    pub lsp_fallback: Option<lsp::Fallback>,
    /// Diagnostics from the language servers, in char offsets (mapped through edits).
    pub diags: Vec<Diag>,
}

#[derive(Clone, Debug)]
pub struct Diag {
    /// Language server that reported it.
    pub server: String,
    pub from: usize,
    pub to: usize,
    /// 1 error, 2 warning, 3 info, 4 hint (LSP severities).
    pub sev: u8,
    pub msg: String,
}

impl Diag {
    pub fn sev_str(&self) -> &'static str {
        match self.sev {
            1 => "error",
            2 => "warning",
            3 => "info",
            _ => "hint",
        }
    }
}

/// Last completion list, kept so `complete_accept` can apply an item by index.
pub struct Completion {
    doc_id: u64,
    rev: u64,
    from: usize,
    cursor: usize,
    items: Vec<Value>,
}

fn mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

impl Doc {
    fn new(id: u64, path: Option<PathBuf>, text: Rope, loader: &Loader) -> Doc {
        let line_ending = auto_detect_line_ending(&text).unwrap_or(LineEnding::LF);
        let language = path.as_deref().and_then(|p| loader.language_for_filename(p)).or_else(|| {
            loader.language_for_shebang(text.slice(..))
        });
        let syntax = language.and_then(|lang| Syntax::new(text.slice(..), lang, loader).ok());
        let cfg_indent = language.and_then(|l| {
            loader.language(l).config().indent.as_ref().map(|i| (i.tab_width, i.unit.clone()))
        });
        let tab_width = cfg_indent.as_ref().map(|i| i.0).unwrap_or(4);
        let indent_style = indent::auto_detect_indent_style(&text)
            .or_else(|| cfg_indent.as_ref().map(|i| IndentStyle::from_str(&i.1)))
            .unwrap_or(IndentStyle::Spaces(4));
        let disk_mtime = path.as_deref().and_then(mtime);
        let changes = ChangeSet::new(text.slice(..));
        let mut doc = Doc {
            id,
            path,
            sel: Selection::point(0),
            history: History::default(),
            changes,
            old_state: None,
            saved_revision: 0,
            rev: 0,
            syntax,
            language,
            line_ending,
            indent_style,
            tab_width,
            top: 0,
            object_sels: Vec::new(),
            restore_cursor: false,
            diff: Vec::new(),
            diff_base: None,
            diff_dirty: Some(Instant::now() - std::time::Duration::from_secs(10)),
            disk_mtime,
            lsp: Vec::new(),
            lsp_fallback: None,
            diags: Vec::new(),
            text,
        };
        // Helix opens with the first char selected (1-wide block).
        doc.sel = Selection::single(0, next_grapheme_boundary(doc.text.slice(..), 0)).ensure_invariants(doc.text.slice(..));
        doc
    }

    pub fn name(&self) -> String {
        self.path
            .as_deref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "[scratch]".into())
    }

    pub fn is_modified(&self) -> bool {
        self.history.current_revision() != self.saved_revision || !self.changes.is_empty()
    }

    /// Number of lines to show: a trailing newline does not open an extra visible line.
    pub fn visible_lines(&self) -> usize {
        let n = self.text.len_lines();
        if n > 1 && self.text.line(n - 1).len_chars() == 0 {
            n - 1
        } else {
            n
        }
    }

    pub fn set_selection(&mut self, sel: Selection) {
        self.sel = sel.ensure_invariants(self.text.slice(..));
    }

    /// Apply a transaction: text, selection, syntax tree. Changes are kept pending until
    /// `commit` (Helix commits after each normal-mode command and when leaving insert mode).
    pub fn apply(&mut self, tx: &Transaction, loader: &Loader) -> bool {
        let old = self.text.clone();
        if self.changes.is_empty() && !tx.changes().is_empty() {
            self.old_state = Some(State { doc: self.text.clone(), selection: self.sel.clone() });
        }
        if !tx.changes().apply(&mut self.text) {
            return false;
        }
        if !tx.changes().is_empty() {
            self.changes = std::mem::replace(&mut self.changes, ChangeSet::new(old.slice(..))).compose(tx.changes().clone());
            self.after_text_change(&old, tx, loader);
        }
        let sel = match tx.selection() {
            Some(s) => s.clone(),
            None => self.sel.clone().map(tx.changes()),
        };
        self.set_selection(sel);
        true
    }

    fn after_text_change(&mut self, old: &Rope, tx: &Transaction, loader: &Loader) {
        self.rev += 1;
        if let Some(syntax) = &mut self.syntax {
            if syntax.update(old.slice(..), self.text.slice(..), tx.changes(), loader).is_err() {
                self.syntax = None;
            }
        }
        self.object_sels.clear();
        self.diff_dirty = Some(Instant::now());
        let changes = tx.changes();
        let len = self.text.len_chars();
        self.diags.retain_mut(|d| {
            d.from = changes.map_pos(d.from, helix_core::Assoc::After).min(len);
            d.to = changes.map_pos(d.to, helix_core::Assoc::Before).max(d.from).min(len);
            true
        });
        self.top = tx.changes().map_pos(self.text_line_to_char_clamped(old, self.top), helix_core::Assoc::Before);
        self.top = self.text.char_to_line(self.top.min(self.text.len_chars()));
    }

    fn text_line_to_char_clamped(&self, rope: &Rope, line: usize) -> usize {
        rope.line_to_char(line.min(rope.len_lines().saturating_sub(1)))
    }

    /// Commit pending changes into undo history.
    pub fn commit(&mut self) {
        if self.changes.is_empty() {
            return;
        }
        let changes = std::mem::replace(&mut self.changes, ChangeSet::new(self.text.slice(..)));
        let tx = Transaction::from(changes).with_selection(self.sel.clone());
        if let Some(old) = self.old_state.take() {
            self.history.commit_revision(&tx, &old);
        }
    }

    fn undo_redo(&mut self, undo: bool, loader: &Loader) -> bool {
        if undo {
            self.commit();
        } else if !self.changes.is_empty() {
            return false;
        }
        let tx = if undo { self.history.undo().cloned() } else { self.history.redo().cloned() };
        let Some(tx) = tx else { return false };
        let old = self.text.clone();
        if !tx.changes().apply(&mut self.text) {
            return false;
        }
        self.after_text_change(&old, &tx, loader);
        let sel = tx.selection().cloned().unwrap_or_else(|| self.sel.clone().map(tx.changes()));
        self.set_selection(sel);
        self.changes = ChangeSet::new(self.text.slice(..));
        true
    }

    /// Replace the whole text (reload from disk) as one undoable change.
    fn replace_text(&mut self, new: Rope, loader: &Loader) {
        self.commit();
        let tx = helix_core::diff::compare_ropes(&self.text, &new);
        self.apply(&tx, loader);
        self.commit();
    }

    pub fn mark_saved(&mut self) {
        self.commit();
        self.saved_revision = self.history.current_revision();
        self.disk_mtime = self.path.as_deref().and_then(mtime);
    }

    /// Recompute git diff marks against HEAD. The HEAD blob is read once per open/save.
    pub fn refresh_diff(&mut self) {
        self.diff_dirty = None;
        let Some(path) = self.path.clone() else {
            self.diff.clear();
            return;
        };
        if self.diff_base.is_none() {
            self.diff_base = Some(gitdiff::head_text(&path));
        }
        self.diff = match self.diff_base.as_ref().unwrap() {
            Some(base) => gitdiff::line_marks(base, &self.text.to_string(), self.visible_lines()),
            None => Vec::new(),
        };
    }

    pub fn invalidate_diff_base(&mut self) {
        self.diff_base = None;
        self.diff_dirty = Some(Instant::now() - std::time::Duration::from_secs(10));
    }
}

pub struct Editor {
    pub loader: Arc<Loader>,
    pub root: PathBuf,
    pub docs: Vec<Doc>,
    pub cur: usize,
    pub mode: Mode,
    pub rows: usize,
    pub cols: usize,
    pub msg: Option<(Level, String)>,
    register: Vec<String>,
    last_search: Option<String>,
    next_id: u64,
    pub scrolloff: usize,
    /// Set by `scroll`: keep the client's chosen top while the primary cursor stays where it
    /// was (buffer index, cursor char). Any cursor move or buffer switch snaps back to the cursor.
    keep_top: Option<(usize, usize)>,
    pub lsp: Option<lsp::Manager>,
    completion: Option<Completion>,
}

/// Result of a client message: messages to push in addition to the frame.
#[derive(Default)]
pub struct Outcome {
    pub msgs: Vec<(Level, String)>,
    /// True when something visible changed and a frame should be sent.
    pub frame: bool,
    /// Absolute paths saved (for Event::Saved).
    pub saved: Vec<PathBuf>,
}

impl Outcome {
    fn frame() -> Self {
        Outcome { frame: true, ..Default::default() }
    }
}

fn whole_line_range(text: RopeSlice, range: &Range) -> (usize, usize) {
    let (s, e) = range.line_range(text);
    (text.line_to_char(s), text.line_to_char((e + 1).min(text.len_lines())))
}

fn selection_is_linewise(selection: &Selection, text: RopeSlice) -> bool {
    selection.ranges().iter().all(|range| {
        if range.slice(text).len_lines() < 2 {
            return false;
        }
        let (s, e) = whole_line_range(text, range);
        s == range.from() && e == range.to()
    })
}

impl Editor {
    pub fn new(loader: Arc<Loader>, root: PathBuf) -> Editor {
        let mut ed = Editor {
            loader,
            root,
            docs: Vec::new(),
            cur: 0,
            mode: Mode::Normal,
            rows: 30,
            cols: 40,
            msg: None,
            register: Vec::new(),
            last_search: None,
            next_id: 1,
            scrolloff: 3,
            keep_top: None,
            lsp: None,
            completion: None,
        };
        ed.new_scratch();
        ed
    }

    pub fn doc(&self) -> &Doc {
        &self.docs[self.cur]
    }

    pub fn doc_mut(&mut self) -> &mut Doc {
        &mut self.docs[self.cur]
    }

    fn new_scratch(&mut self) {
        let id = self.next_id;
        self.next_id += 1;
        let doc = Doc::new(id, None, Rope::from("\n"), &self.loader);
        self.docs.push(doc);
        self.cur = self.docs.len() - 1;
    }

    fn set_msg(&mut self, level: Level, text: impl Into<String>) {
        self.msg = Some((level, text.into()));
    }

    pub fn set_viewport(&mut self, rows: usize, cols: usize) {
        self.rows = rows.max(1);
        self.cols = cols.max(1);
        self.ensure_cursor_in_view();
    }

    // ---------------------------------------------------------------- buffers

    /// Open (or switch to) a file. `abs` must already be resolved inside the root.
    pub fn open(&mut self, abs: &Path, line: Option<usize>) -> Result<(), String> {
        self.leave_insert();
        if let Some(i) = self.docs.iter().position(|d| d.path.as_deref() == Some(abs)) {
            self.cur = i;
        } else {
            let text = match std::fs::read(abs) {
                Ok(bytes) => Rope::from(String::from_utf8_lossy(&bytes).as_ref()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Rope::new(),
                Err(e) => return Err(format!("open {}: {e}", abs.display())),
            };
            if abs.is_dir() {
                return Err(format!("{} is a folder", abs.display()));
            }
            let id = self.next_id;
            self.next_id += 1;
            let mut doc = Doc::new(id, Some(abs.to_path_buf()), text, &self.loader);
            self.attach_lsp(&mut doc);
            // Replace an untouched scratch buffer instead of piling them up.
            if self.doc().path.is_none() && !self.doc().is_modified() && self.doc().text.len_chars() <= 1 {
                self.docs[self.cur] = doc;
            } else {
                self.docs.push(doc);
                self.cur = self.docs.len() - 1;
            }
        }
        // Compute gutter marks now so the first frame isn't blank (one `git show`, cheap).
        if self.doc().diff_dirty.is_some() && self.doc().diff.is_empty() {
            self.doc_mut().refresh_diff();
        }
        if let Some(line) = line {
            self.goto_line(line);
        }
        self.ensure_cursor_in_view();
        Ok(())
    }

    fn goto_line(&mut self, line: usize) {
        let doc = self.doc_mut();
        let text = doc.text.slice(..);
        let line = line.min(doc.visible_lines().saturating_sub(1));
        let pos = text.line_to_char(line);
        let sel = Selection::point(pos);
        doc.set_selection(sel);
    }

    pub fn save(&mut self, force: bool, path: Option<PathBuf>) -> Result<PathBuf, String> {
        self.leave_insert();
        let doc = self.doc_mut();
        if let Some(p) = path {
            doc.path = Some(p);
            doc.invalidate_diff_base();
        }
        let Some(path) = doc.path.clone() else {
            return Err("scratch buffer has no path: use :w <project/path>".into());
        };
        if !force {
            if let (Some(known), Some(now)) = (doc.disk_mtime, mtime(&path)) {
                if now > known {
                    return Err(format!("{} changed on disk since it was opened (:w! to overwrite, :reload to take theirs)", doc.name()));
                }
            }
        }
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut f = std::fs::File::create(&path).map_err(|e| format!("write {}: {e}", path.display()))?;
        doc.text.write_to(&mut f).map_err(|e| format!("write {}: {e}", path.display()))?;
        drop(f);
        doc.mark_saved();
        doc.invalidate_diff_base();
        let rev = doc.rev;
        for a in doc.lsp.iter_mut() {
            a.sync(&path, &doc.text, rev);
            a.did_save(&path);
        }
        Ok(path)
    }

    fn close(&mut self, force: bool) -> Result<(), String> {
        self.leave_insert();
        if self.doc().is_modified() && !force {
            return Err(format!("{} has unsaved changes (:q! to discard)", self.doc().name()));
        }
        let doc = self.docs.remove(self.cur);
        if let Some(p) = &doc.path {
            doc.lsp.iter().for_each(|a| a.did_close(p));
        }
        if self.docs.is_empty() {
            self.new_scratch();
        } else {
            self.cur = self.cur.min(self.docs.len() - 1);
        }
        Ok(())
    }

    fn reload(&mut self) -> Result<String, String> {
        self.leave_insert();
        let loader = self.loader.clone();
        let doc = self.doc_mut();
        let Some(path) = doc.path.clone() else { return Err("scratch buffer has no file".into()) };
        let bytes = std::fs::read(&path).map_err(|e| format!("reload: {e}"))?;
        let new = Rope::from(String::from_utf8_lossy(&bytes).as_ref());
        doc.replace_text(new, &loader);
        doc.mark_saved();
        Ok(format!("reloaded {}", doc.name()))
    }

    /// Files changed on disk (from the watcher). Returns messages; reloads clean buffers.
    pub fn on_disk_change(&mut self, paths: &[PathBuf]) -> Outcome {
        let mut out = Outcome::default();
        let loader = self.loader.clone();
        let cur_id = self.doc().id;
        for doc in self.docs.iter_mut() {
            let Some(path) = doc.path.clone() else { continue };
            if !paths.iter().any(|p| p == &path) {
                continue;
            }
            // A late watcher event for a write from before we read the file: nothing changed since.
            if doc.disk_mtime.is_some() && mtime(&path) == doc.disk_mtime {
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else { continue };
            let new = String::from_utf8_lossy(&bytes);
            if doc.text == new.as_ref() {
                doc.disk_mtime = mtime(&path);
                continue;
            }
            if doc.is_modified() {
                out.msgs.push((Level::Warn, format!("{} changed on disk (:reload to take theirs)", doc.name())));
            } else {
                doc.replace_text(Rope::from(new.as_ref()), &loader);
                doc.mark_saved();
                out.msgs.push((Level::Info, format!("reloaded {}", doc.name())));
                if doc.id == cur_id {
                    out.frame = true;
                }
            }
        }
        out
    }

    /// helide's `:unwrapmd`: join hard-wrapped Markdown in the selections (any longer than one
    /// character), or in the whole buffer when it is a Markdown file. One undoable change.
    fn unwrap_md(&mut self) -> Result<String, String> {
        let loader = self.loader.clone();
        let lang = self.doc().language.map(|l| loader.language(l).config().language_id.clone());
        let doc = self.doc_mut();
        let le = doc.line_ending.as_str();
        let old = doc.text.clone();
        let ranges: Vec<(usize, usize)> = doc.sel.ranges().iter().filter(|r| r.len() > 1).map(|r| (r.from(), r.to())).collect();
        let new = if !ranges.is_empty() {
            let mut new = old.clone();
            // last range first, so earlier offsets stay valid
            for &(from, to) in ranges.iter().rev() {
                let original = old.slice(from..to).to_string();
                let mut out = crate::unwrap_md::unwrap(&original, le);
                if original.ends_with('\n') {
                    out.push_str(le);
                }
                new.remove(from..to);
                new.insert(from, &out);
            }
            new
        } else {
            if lang.as_deref() != Some("markdown") {
                return Err("not a Markdown file: select the text to unwrap first".into());
            }
            let mut out = crate::unwrap_md::unwrap(&old.to_string(), le);
            if old.len_chars() > 0 && old.char(old.len_chars() - 1) == '\n' {
                out.push_str(le);
            }
            Rope::from_str(&out)
        };
        if new == old {
            return Ok("nothing to unwrap".into());
        }
        let (before, after) = (old.len_lines(), new.len_lines());
        doc.replace_text(new, &loader);
        Ok(format!("unwrapped {before} lines into {after} (u undoes)"))
    }

    /// Switch to an open buffer by its id (quick switcher; works for scratch buffers too).
    pub fn switch_to(&mut self, id: u64) -> Result<(), String> {
        let i = self.docs.iter().position(|d| d.id == id).ok_or_else(|| format!("no buffer {id}"))?;
        self.leave_insert();
        self.cur = i;
        self.ensure_cursor_in_view();
        Ok(())
    }

    /// JSON list for `buffers` replies and GET /api/buffers.
    pub fn buffers_json(&self) -> serde_json::Value {
        let items: Vec<_> = self
            .docs
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let path = d.path.as_deref().map(|p| rel(&self.root, p));
                serde_json::json!({"id": d.id, "path": path.clone().unwrap_or_default(), "name": d.name(),
                    "project": path.as_deref().and_then(|p| p.split('/').next()),
                    "modified": d.is_modified(), "current": i == self.cur})
            })
            .collect();
        serde_json::json!({"t": "buffers", "items": items})
    }

    pub fn buffers(&self) -> Vec<(String, String, bool, bool)> {
        self.docs
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let p = d.path.as_deref().map(|p| rel(&self.root, p)).unwrap_or_default();
                (p, d.name(), d.is_modified(), i == self.cur)
            })
            .collect()
    }

    // ---------------------------------------------------------------- language servers

    fn attach_lsp(&mut self, doc: &mut Doc) {
        let (Some(mgr), Some(lang), Some(path)) = (self.lsp.as_mut(), doc.language, doc.path.clone()) else { return };
        let Ok(rel) = path.strip_prefix(&self.root) else { return };
        let Some(project) = rel.components().next() else { return };
        let project = self.root.join(project);
        (doc.lsp, doc.lsp_fallback) = mgr.attach(&self.loader, lang, &path, &project);
        let rev = doc.rev;
        for a in doc.lsp.iter_mut() {
            a.sync(&path, &doc.text, rev);
        }
    }

    /// `status.lsp` for the current buffer: the preferred running server, else why there is none.
    pub fn lsp_status(&self) -> Value {
        let doc = self.doc();
        if doc.path.is_none() {
            return Value::Null;
        }
        let pick = doc
            .lsp
            .iter()
            .find(|a| a.server.ready())
            .or_else(|| doc.lsp.iter().find(|a| a.server.alive.load(std::sync::atomic::Ordering::Relaxed)))
            .or(doc.lsp.first());
        if let Some(a) = pick {
            let (st, detail, _) = a.server.status();
            let state = match st {
                lsp::State::Starting => "starting",
                lsp::State::Ready => "ready",
                lsp::State::Error => "error",
            };
            let progress = doc.lsp.iter().find_map(|a| a.server.status().2);
            return json!({"name": a.server.name, "state": state, "detail": detail, "progress": progress});
        }
        match &doc.lsp_fallback {
            Some(f) => json!({"name": f.name, "state": f.state, "detail": f.detail, "progress": null}),
            None => Value::Null,
        }
    }

    /// Push pending edits to the servers (called on a timer and before every request).
    pub fn sync_lsp(&mut self) {
        for doc in self.docs.iter_mut() {
            let Some(path) = doc.path.clone() else { continue };
            let rev = doc.rev;
            for a in doc.lsp.iter_mut() {
                a.sync(&path, &doc.text, rev);
            }
        }
    }

    /// Store diagnostics for `path`. Returns true when they belong to the visible buffer.
    pub fn set_diagnostics(&mut self, server: &str, path: &Path, diags: &[Value]) -> bool {
        let cur = self.cur;
        let mut visible = false;
        for (i, doc) in self.docs.iter_mut().enumerate() {
            if !doc.path.as_deref().is_some_and(|p| lsp::same_path(p, path)) {
                continue;
            }
            doc.diags.retain(|d| d.server != server);
            let new: Vec<Diag> = diags
                .iter()
                .filter_map(|d| {
                    let (from, to) = lsp::from_lsp_range(&doc.text, d.get("range")?)?;
                    let sev = d.get("severity").and_then(Value::as_u64).unwrap_or(1).clamp(1, 4) as u8;
                    let mut msg = d.get("message").and_then(Value::as_str).unwrap_or("").to_string();
                    if let Some(src) = d.get("source").and_then(Value::as_str) {
                        msg = format!("{msg} ({src})");
                    }
                    Some(Diag { server: server.to_string(), from, to, sev, msg })
                })
                .collect();
            doc.diags.extend(new);
            doc.diags.sort_by_key(|d| (d.from, d.sev));
            visible |= i == cur;
        }
        visible
    }

    /// Server and textDocument/position params for a request at the primary cursor.
    /// `cap` is the server capability that must be present.
    pub fn lsp_params(&mut self, cap: &str) -> Result<(Arc<lsp::Server>, Value), String> {
        self.sync_lsp();
        let doc = self.doc();
        let Some(path) = doc.path.as_deref() else { return Err("scratch buffer has no language server".into()) };
        let Some(a) = doc.lsp.iter().find(|a| a.server.has(cap)) else {
            return Err(match (doc.lsp.first(), doc.language) {
                (Some(a), _) if !a.server.ready() => format!("{} is still starting", a.server.name),
                (Some(a), _) => format!("{} can't do that", a.server.name),
                (None, Some(l)) => format!("no language server installed for {}", self.loader.language(l).config().language_id),
                (None, None) => "no language server for this file".into(),
            });
        };
        let pos = doc.sel.primary().cursor(doc.text.slice(..));
        let params = json!({"textDocument": {"uri": lsp::uri_of(path)}, "position": lsp::to_lsp_pos(&doc.text, pos)});
        Ok((a.server.clone(), params))
    }

    /// Apply a go-to-definition response: open the file (inside the projects root) and select
    /// the symbol.
    pub fn apply_definition(&mut self, resp: &Value) -> Result<(), String> {
        let (path, range) = lsp::first_location(resp).ok_or("no definition found")?;
        if !path.starts_with(&self.root) {
            let line = range.pointer("/start/line").and_then(Value::as_u64).unwrap_or(0) + 1;
            return Err(format!("defined in {}:{line} (outside the projects folder)", path.display()));
        }
        self.open(&path, None)?;
        let doc = self.doc_mut();
        if let Some((from, to)) = lsp::from_lsp_range(&doc.text, &range) {
            let sel = if to > from { Selection::single(from, to) } else { Selection::single(from, next_grapheme_boundary(doc.text.slice(..), from)) };
            doc.set_selection(sel);
        }
        self.doc_mut().object_sels.clear();
        self.ensure_cursor_in_view();
        Ok(())
    }

    /// Word prefix before the primary cursor: (start, cursor) in chars.
    fn completion_prefix(&self) -> (usize, usize) {
        let doc = self.doc();
        let text = doc.text.slice(..);
        let cursor = doc.sel.primary().cursor(text);
        let mut start = cursor;
        while start > 0 {
            let c = text.char(start - 1);
            if c.is_alphanumeric() || c == '_' || c == '$' {
                start -= 1;
            } else {
                break;
            }
        }
        (start, cursor)
    }

    /// Filter, sort and keep a completion response; returns the `completion` message.
    pub fn take_completion(&mut self, resp: &Value) -> Value {
        let items = match resp {
            Value::Array(a) => a.clone(),
            Value::Object(o) => o.get("items").and_then(Value::as_array).cloned().unwrap_or_default(),
            _ => Vec::new(),
        };
        let (from, cursor) = self.completion_prefix();
        let doc = self.doc();
        let prefix: String = doc.text.slice(from..cursor).to_string().to_lowercase();
        let label = |i: &Value| i.get("label").and_then(Value::as_str).unwrap_or("").to_string();
        let filter_text = |i: &Value| i.get("filterText").and_then(Value::as_str).map(str::to_owned).unwrap_or_else(|| label(i));
        let mut items: Vec<Value> = items.into_iter().filter(|i| filter_text(i).to_lowercase().contains(&prefix)).collect();
        items.sort_by_key(|i| {
            let f = filter_text(i).to_lowercase();
            let sort = i.get("sortText").and_then(Value::as_str).map(str::to_owned).unwrap_or_else(|| label(i));
            (!f.starts_with(&prefix), sort)
        });
        items.truncate(50);
        let text = doc.text.slice(..);
        let line = text.char_to_line(cursor);
        let col = |p: usize| -> usize { text.slice(text.line_to_char(line)..p).chars().map(char::len_utf16).sum() };
        let wire: Vec<Value> = items
            .iter()
            .map(|i| json!({"label": label(i), "detail": i.get("detail"), "kind": completion_kind(i.get("kind").and_then(Value::as_u64))}))
            .collect();
        let msg = json!({"t": "completion", "l": line, "from": col(from), "to": col(cursor), "items": wire});
        self.completion = Some(Completion { doc_id: doc.id, rev: doc.rev, from, cursor, items });
        msg
    }

    /// Insert completion item `index` from the last `completion` reply.
    pub fn accept_completion(&mut self, index: usize) -> Result<(), String> {
        let c = self.completion.take().ok_or("no completion to accept")?;
        if c.doc_id != self.doc().id || c.rev != self.doc().rev {
            return Err("completion is out of date".into());
        }
        let item = c.items.get(index).ok_or("no such completion item")?.clone();
        let snippet = item.get("insertTextFormat").and_then(Value::as_u64) == Some(2);
        let clean = |s: &str| if snippet { lsp::strip_snippet(s) } else { s.to_string() };
        let loader = self.loader.clone();
        let doc = self.doc_mut();
        let mut changes: Vec<(usize, usize, Option<Tendril>)> = Vec::new();
        let edit = item.get("textEdit");
        match edit {
            Some(e) => {
                let range = e.get("range").or_else(|| e.get("insert")).ok_or("bad completion edit")?;
                let (a, b) = lsp::from_lsp_range(&doc.text, range).ok_or("bad completion range")?;
                // The server's range ends where the request was made; extend over chars typed since.
                let b = b.max(c.cursor);
                let new = clean(e.get("newText").and_then(Value::as_str).unwrap_or(""));
                changes.push((a, b, Some(new.as_str().into())));
            }
            None => {
                let t = item.get("insertText").or_else(|| item.get("label")).and_then(Value::as_str).unwrap_or("");
                changes.push((c.from, c.cursor, Some(clean(t).as_str().into())));
            }
        }
        for e in item.get("additionalTextEdits").and_then(Value::as_array).into_iter().flatten() {
            if let (Some(r), Some(t)) = (e.get("range"), e.get("newText").and_then(Value::as_str)) {
                if let Some((a, b)) = lsp::from_lsp_range(&doc.text, r) {
                    changes.push((a, b, Some(t.into())));
                }
            }
        }
        changes.sort_by_key(|c| c.0);
        // Drop overlapping edits (keep the main one).
        let mut kept: Vec<(usize, usize, Option<Tendril>)> = Vec::new();
        for ch in changes {
            if kept.last().is_none_or(|l| ch.0 >= l.1) {
                kept.push(ch);
            }
        }
        let main_end = {
            let main = edit
                .and_then(|e| e.get("range").or_else(|| e.get("insert")))
                .and_then(|r| lsp::from_lsp_range(&doc.text, r))
                .map(|(a, _)| a)
                .unwrap_or(c.from);
            main
        };
        let tx = Transaction::change(&doc.text, kept.into_iter());
        // Cursor goes to the end of the inserted main text.
        let new_pos = {
            let inserted = tx.changes().map_pos(main_end, helix_core::Assoc::Before);
            let mut end = inserted;
            let mut probe = tx.changes().map_pos(c.cursor, helix_core::Assoc::After);
            if probe < end {
                probe = end;
            }
            end = probe;
            end
        };
        doc.apply(&tx, &loader);
        doc.set_selection(Selection::point(new_pos));
        if self.mode == Mode::Normal {
            self.doc_mut().commit();
        }
        self.ensure_cursor_in_view();
        Ok(())
    }

    // ---------------------------------------------------------------- session restore

    pub fn set_register(&mut self, text: String) {
        self.register = vec![text];
    }

    pub fn registers(&self) -> (Vec<String>, Option<String>) {
        (self.register.clone(), self.last_search.clone())
    }

    /// Add a buffer from a saved session. `text` is the unsaved content (None = as on disk); it
    /// is applied as one undoable change over the disk version so the buffer shows modified.
    pub fn restore_doc(&mut self, path: Option<PathBuf>, text: Option<Rope>, sel: Option<Selection>, top: usize) {
        let disk = path
            .as_deref()
            .and_then(|p| std::fs::read(p).ok())
            .map(|b| Rope::from(String::from_utf8_lossy(&b).as_ref()))
            .unwrap_or_else(|| if path.is_none() { Rope::from("\n") } else { Rope::new() });
        let id = self.next_id;
        self.next_id += 1;
        let loader = self.loader.clone();
        let mut doc = Doc::new(id, path, disk, &loader);
        self.attach_lsp(&mut doc);
        if let Some(t) = text {
            if doc.text != t {
                let tx = helix_core::diff::compare_ropes(&doc.text, &t);
                doc.apply(&tx, &loader);
                doc.commit();
            }
        }
        if let Some(sel) = sel {
            let len = doc.text.len_chars();
            let sel = sel.transform(|r| Range::new(r.anchor.min(len), r.head.min(len)));
            doc.set_selection(sel);
        }
        doc.top = top.min(doc.visible_lines().saturating_sub(1));
        self.docs.push(doc);
    }

    /// Drop the startup scratch buffer if anything was restored and pick the active buffer.
    pub fn finish_restore(&mut self, cur: Option<usize>, insert: bool, register: Vec<String>, last_search: Option<String>) {
        if self.docs.len() > 1 {
            self.docs.remove(0);
        }
        self.cur = cur.unwrap_or(0).min(self.docs.len() - 1);
        self.mode = if insert { Mode::Insert } else { Mode::Normal };
        self.register = register;
        self.last_search = last_search;
    }

    // ---------------------------------------------------------------- viewport

    pub fn ensure_cursor_in_view(&mut self) {
        let rows = self.rows;
        let so = self.scrolloff.min(rows.saturating_sub(1) / 2);
        let cur = self.cur;
        let doc = &mut self.docs[cur];
        let text = doc.text.slice(..);
        let pos = doc.sel.primary().cursor(text);
        if self.keep_top == Some((cur, pos)) {
            let max_top = doc.visible_lines().saturating_sub(1);
            doc.top = doc.top.min(max_top);
            return;
        }
        self.keep_top = None;
        let line = text.char_to_line(pos);
        if line < doc.top + so {
            doc.top = line.saturating_sub(so);
        } else if line + so >= doc.top + rows {
            doc.top = (line + so + 1).saturating_sub(rows);
        }
        let max_top = doc.visible_lines().saturating_sub(1);
        doc.top = doc.top.min(max_top);
    }

    pub fn scroll_to(&mut self, top: usize) {
        let cur = self.cur;
        let doc = self.doc_mut();
        doc.top = top.min(doc.visible_lines().saturating_sub(1));
        let text = doc.text.slice(..);
        let pos = doc.sel.primary().cursor(text);
        self.keep_top = Some((cur, pos));
    }

    // ---------------------------------------------------------------- insert mode

    fn leave_insert(&mut self) {
        if self.mode == Mode::Insert {
            self.normal_mode();
        }
        self.doc_mut().commit();
    }

    fn normal_mode(&mut self) {
        if self.mode != Mode::Insert {
            return;
        }
        self.mode = Mode::Normal;
        let loader = self.loader.clone();
        let doc = self.doc_mut();
        try_restore_indent(doc, &loader);
        if doc.restore_cursor {
            let text = doc.text.slice(..);
            let sel = doc.sel.clone().transform(|range| {
                let mut head = range.to();
                if range.head > range.anchor {
                    head = prev_grapheme_boundary(text, head);
                }
                Range::new(range.from(), head)
            });
            doc.set_selection(sel);
            doc.restore_cursor = false;
        }
        doc.commit();
    }

    /// `input`: insert typed text at every cursor (insert mode). In normal mode we switch to
    /// insert first so a stray keystroke is never lost.
    pub fn input(&mut self, s: &str) {
        if self.mode != Mode::Insert {
            self.insert_mode();
        }
        let loader = self.loader.clone();
        let pairs = AutoPairs::default();
        let mut chars = s.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '\r' {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                self.insert_newline();
                continue;
            }
            if c == '\n' {
                self.insert_newline();
                continue;
            }
            let doc = self.doc_mut();
            let text = &doc.text;
            let tx = Transaction::change_by_and_with_selection(text, &doc.sel, |range| {
                // Only auto-pair single keystrokes; pasted text goes in verbatim.
                if s.chars().count() == 1 {
                    if let Some((change, r)) = auto_pairs::hook_insert(text, range, c, &pairs) {
                        return (change, Some(r));
                    }
                }
                let cursor = range.cursor(text.slice(..));
                ((cursor, cursor, Some(Tendril::from_iter([c]))), None)
            });
            doc.apply(&tx, &loader);
        }
        self.ensure_cursor_in_view();
    }

    pub fn key(&mut self, key: &str) -> Result<(), String> {
        if self.mode != Mode::Insert {
            // Keys are insert-mode only; in normal mode map the arrows to motions.
            return match key {
                "Left" => self.cmd("move_char_left", 1).map(|_| ()),
                "Right" => self.cmd("move_char_right", 1).map(|_| ()),
                "Up" => self.cmd("move_line_up", 1).map(|_| ()),
                "Down" => self.cmd("move_line_down", 1).map(|_| ()),
                "Home" => self.cmd("goto_line_start", 1).map(|_| ()),
                "End" => self.cmd("goto_line_end", 1).map(|_| ()),
                _ => Ok(()),
            };
        }
        let loader = self.loader.clone();
        match key {
            "Backspace" => self.delete_char_backward(),
            "Delete" => {
                let doc = self.doc_mut();
                let text = doc.text.slice(..);
                let tx = Transaction::delete_by_selection(&doc.text, &doc.sel, |range| {
                    let pos = range.cursor(text);
                    (pos, next_grapheme_boundary(text, pos))
                });
                doc.apply(&tx, &loader);
            }
            "Enter" => self.insert_newline(),
            "Tab" => {
                let doc = self.doc_mut();
                let style = doc.indent_style;
                let tx = Transaction::change(
                    &doc.text,
                    doc.sel.ranges().iter().map(|range| {
                        let text = doc.text.slice(..);
                        let cursor = range.cursor(text);
                        let indent = if let IndentStyle::Spaces(w) = style {
                            let line_start = text.line_to_char(range.cursor_line(text));
                            let offset = (cursor - line_start) % w as usize;
                            Tendril::from(style.as_str()).split_off(offset)
                        } else {
                            Tendril::from(style.as_str())
                        };
                        (cursor, cursor, Some(indent))
                    }),
                );
                doc.apply(&tx, &loader);
            }
            "Left" | "Right" | "Up" | "Down" => {
                let (dir, vertical) = match key {
                    "Left" => (Direction::Backward, false),
                    "Right" => (Direction::Forward, false),
                    "Up" => (Direction::Backward, true),
                    _ => (Direction::Forward, true),
                };
                self.move_impl(if vertical { movement::move_vertically } else { movement::move_horizontally }, dir, 1, Movement::Move);
            }
            "Home" => self.goto_line_start(),
            "End" => {
                // Insert-mode End goes past the last char (to the newline).
                let doc = self.doc_mut();
                let text = doc.text.slice(..);
                let sel = doc.sel.clone().transform(|range| {
                    let line = range.cursor_line(text);
                    range.put_cursor(text, line_end_char_index(&text, line), false)
                });
                doc.set_selection(sel);
            }
            other => return Err(format!("unknown key {other}")),
        }
        self.ensure_cursor_in_view();
        Ok(())
    }

    fn delete_char_backward(&mut self) {
        let loader = self.loader.clone();
        let doc = self.doc_mut();
        let pairs = AutoPairs::default();
        let text = doc.text.slice(..);
        let tab_width = doc.tab_width;
        let indent_width = doc.indent_style.indent_width(tab_width);
        let tx = Transaction::delete_by_and_with_selection(&doc.text, &doc.sel, |range| {
            let pos = range.cursor(text);
            if pos == 0 {
                return ((pos, pos), None);
            }
            dedent(text, range, tab_width, indent_width)
                .map(|d| (d, None))
                .or_else(|| auto_pairs::hook_delete(&doc.text, range, &pairs).map(|(d, r)| (d, Some(r))))
                .unwrap_or_else(|| ((prev_grapheme_boundary(text, pos), pos), None))
        });
        doc.apply(&tx, &loader);
    }

    fn insert_newline(&mut self) {
        let loader = self.loader.clone();
        let doc = self.doc_mut();
        let text = doc.text.slice(..);
        let contents = &doc.text;
        let line_ending = doc.line_ending.as_str();
        let pairs = AutoPairs::default();
        let mut ranges = SmallVec::<[Range; 1]>::with_capacity(doc.sel.len());
        let mut global_offs: isize = 0;
        let mut new_text = String::new();
        let mut last_pos = 0;
        let mut tx = Transaction::change_by_selection(contents, &doc.sel, |range| {
            let mut chars_deleted = 0;
            let pos = range.cursor(text);
            let prev = if pos == 0 { ' ' } else { contents.char(pos - 1) };
            let curr = contents.get_char(pos).unwrap_or(' ');
            let current_line = text.char_to_line(pos);
            let line_start = text.line_to_char(current_line);
            let (from, to, local_offs) = if let Some(idx) = text.slice(line_start..pos).last_non_whitespace_char() {
                let first_trailing_ws = (line_start + idx + 1).clamp(last_pos, pos);
                last_pos = pos;
                let indent = indent::indent_for_newline(
                    &loader,
                    doc.syntax.as_ref(),
                    &IndentationHeuristic::Hybrid,
                    &doc.indent_style,
                    doc.tab_width,
                    text,
                    current_line,
                    pos,
                    current_line,
                );
                let on_pair = pairs.get(prev).is_some_and(|p| p.open == prev && p.close == curr);
                let local_offs = if on_pair {
                    let inner = indent.clone() + doc.indent_style.as_str();
                    new_text.push_str(line_ending);
                    new_text.push_str(&inner);
                    let o = new_text.chars().count();
                    new_text.push_str(line_ending);
                    new_text.push_str(&indent);
                    o
                } else {
                    new_text.push_str(line_ending);
                    new_text.push_str(&indent);
                    new_text.chars().count()
                };
                chars_deleted = pos - first_trailing_ws;
                (first_trailing_ws, pos, local_offs as isize - chars_deleted as isize)
            } else {
                new_text.push_str(line_ending);
                (line_start, line_start, new_text.chars().count() as isize)
            };
            let new_range = if range.cursor(text) > range.anchor {
                Range::new((range.anchor as isize + global_offs) as usize, (range.head as isize + local_offs + global_offs) as usize)
            } else {
                Range::new(
                    (range.anchor as isize + local_offs + global_offs) as usize,
                    (range.head as isize + local_offs + global_offs) as usize,
                )
            };
            ranges.push(new_range);
            global_offs += new_text.chars().count() as isize - chars_deleted as isize;
            let t = Tendril::from(new_text.as_str());
            new_text.clear();
            (from, to, Some(t))
        });
        tx = tx.with_selection(Selection::new(ranges, doc.sel.primary_index()));
        doc.apply(&tx, &loader);
    }

    fn insert_mode(&mut self) {
        self.mode = Mode::Insert;
        let doc = self.doc_mut();
        let sel = doc.sel.clone().transform(|r| Range::new(r.to(), r.from()));
        doc.set_selection(sel);
    }

    fn append_mode(&mut self) {
        self.mode = Mode::Insert;
        let loader = self.loader.clone();
        let doc = self.doc_mut();
        doc.restore_cursor = true;
        let end = doc.text.len_chars();
        let last = *doc.sel.ranges().last().unwrap();
        if !last.is_empty() && last.to() == end {
            let tx = Transaction::change(&doc.text, [(end, end, Some(doc.line_ending.as_str().into()))].into_iter());
            doc.apply(&tx, &loader);
        }
        let text = doc.text.slice(..);
        let sel = doc.sel.clone().transform(|r| Range::new(r.from(), next_grapheme_boundary(text, r.to())));
        doc.set_selection(sel);
    }

    fn open_line(&mut self, below: bool, count: usize) {
        self.mode = Mode::Insert;
        let loader = self.loader.clone();
        let doc = self.doc_mut();
        let text = doc.text.slice(..);
        let mut offs = 0;
        let mut ranges = SmallVec::<[Range; 1]>::with_capacity(doc.sel.len());
        let le = doc.line_ending;
        let tx = Transaction::change_by_selection(&doc.text, &doc.sel, |range| {
            let curr_line = text.char_to_line(if below { prev_grapheme_boundary(text, range.to()) } else { range.from() });
            let next_line = if below { curr_line + 1 } else { curr_line };
            let above_next = next_line.saturating_sub(1);
            let (above_end, above_end_w) =
                if next_line == 0 { (0, 0) } else { (line_end_char_index(&text, above_next), le.len_chars()) };
            let indent = indent::indent_for_newline(
                &loader,
                doc.syntax.as_ref(),
                &IndentationHeuristic::Hybrid,
                &doc.indent_style,
                doc.tab_width,
                text,
                above_next,
                above_end,
                curr_line,
            );
            let indent_len = indent.chars().count();
            let mut s = String::new();
            if !below && next_line == 0 {
                s.push_str(&indent);
                s.push_str(le.as_str());
            } else {
                s.push_str(le.as_str());
                s.push_str(&indent);
            }
            let s = s.repeat(count);
            let pos = offs + above_end + above_end_w;
            for i in 0..count {
                ranges.push(Range::point(pos + i * (le.len_chars() + indent_len) + indent_len));
            }
            offs += s.chars().count();
            (above_end, above_end, Some(s.into()))
        });
        let tx = tx.with_selection(Selection::new(ranges, doc.sel.primary_index()));
        doc.apply(&tx, &loader);
    }

    // ---------------------------------------------------------------- normal mode commands

    fn move_impl(
        &mut self,
        f: fn(RopeSlice, Range, Direction, usize, Movement, &TextFormat, &mut TextAnnotations) -> Range,
        dir: Direction,
        count: usize,
        behaviour: Movement,
    ) {
        let doc = self.doc_mut();
        let text = doc.text.slice(..);
        let fmt = TextFormat { tab_width: doc.tab_width as u16, ..Default::default() };
        let mut ann = TextAnnotations::default();
        let sel = doc.sel.clone().transform(|r| f(text, r, dir, count, behaviour, &fmt, &mut ann));
        doc.set_selection(sel);
    }

    fn word_impl(&mut self, f: fn(RopeSlice, Range, usize) -> Range, count: usize) {
        let doc = self.doc_mut();
        let text = doc.text.slice(..);
        let sel = doc.sel.clone().transform(|r| f(text, r, count));
        doc.set_selection(sel);
    }

    fn put_cursor_each(&mut self, f: impl Fn(RopeSlice, &Range) -> Option<usize>) {
        let doc = self.doc_mut();
        let text = doc.text.slice(..);
        let sel = doc.sel.clone().transform(|r| match f(text, &r) {
            Some(pos) => r.put_cursor(text, pos, false),
            None => r,
        });
        doc.set_selection(sel);
    }

    fn goto_line_start(&mut self) {
        self.put_cursor_each(|text, r| Some(text.line_to_char(r.cursor_line(text))));
    }

    fn page(&mut self, down: bool, half: bool, count: usize) {
        let rows = self.rows;
        let amount = if half { (rows / 2).max(1) } else { rows.saturating_sub(2).max(1) } * count;
        {
            let doc = self.doc_mut();
            let max_top = doc.visible_lines().saturating_sub(1);
            doc.top = if down { (doc.top + amount).min(max_top) } else { doc.top.saturating_sub(amount) };
        }
        self.move_impl(
            movement::move_vertically,
            if down { Direction::Forward } else { Direction::Backward },
            amount,
            Movement::Move,
        );
    }

    fn with_syntax(&mut self, f: fn(&Syntax, RopeSlice, Selection) -> Selection) -> bool {
        let doc = self.doc_mut();
        let Some(syntax) = doc.syntax.as_ref() else { return false };
        let text = doc.text.slice(..);
        let sel = f(syntax, text, doc.sel.clone());
        doc.set_selection(sel);
        true
    }

    fn yank(&mut self) -> usize {
        let doc = self.doc();
        let text = doc.text.slice(..);
        self.register = doc.sel.fragments(text).map(Cow::into_owned).collect();
        self.register.len()
    }

    fn delete_selection(&mut self, change: bool) {
        let loader = self.loader.clone();
        self.yank();
        let linewise = selection_is_linewise(&self.doc().sel, self.doc().text.slice(..));
        let doc = self.doc_mut();
        let tx = Transaction::delete_by_selection(&doc.text, &doc.sel, |r| (r.from(), r.to()));
        doc.apply(&tx, &loader);
        if change {
            if linewise {
                self.open_line(false, 1);
            } else {
                self.mode = Mode::Insert;
            }
        }
    }

    fn paste(&mut self, after: bool, count: usize) {
        if self.register.is_empty() {
            self.set_msg(Level::Warn, "register is empty");
            return;
        }
        let loader = self.loader.clone();
        let values = self.register.clone();
        let doc = self.doc_mut();
        let linewise = values.iter().any(|v| get_line_ending_of_str(v).is_some());
        let le = doc.line_ending.as_str();
        let map_value = |v: &str| {
            let v = v.replace("\r\n", "\n");
            let v = if le == "\n" { v } else { v.replace('\n', le) };
            Tendril::from(v.repeat(count).as_str())
        };
        let last = map_value(values.last().unwrap());
        let mut values = values.iter().map(|v| map_value(v)).chain(std::iter::repeat(last));
        let text = doc.text.slice(..);
        let mut offset = 0;
        let mut ranges = SmallVec::<[Range; 1]>::with_capacity(doc.sel.len());
        let tx = Transaction::change_by_selection(&doc.text, &doc.sel, |range| {
            let pos = match (after, linewise) {
                (false, true) => text.line_to_char(text.char_to_line(range.from())),
                (true, true) => text.line_to_char((range.line_range(text).1 + 1).min(text.len_lines())),
                (false, false) => range.from(),
                (true, false) => range.to(),
            };
            let value = values.next();
            let len = value.as_ref().map(|v| v.chars().count()).unwrap_or(0);
            let anchor = offset + pos;
            ranges.push(Range::new(anchor, anchor + len).with_direction(range.direction()));
            offset += len;
            (pos, pos, value)
        });
        let tx = tx.with_selection(Selection::new(ranges, doc.sel.primary_index()));
        doc.apply(&tx, &loader);
    }

    fn lines_of_selection(&self) -> Vec<usize> {
        let doc = self.doc();
        let text = doc.text.slice(..);
        let mut lines: Vec<usize> = doc
            .sel
            .iter()
            .flat_map(|r| {
                let (s, e) = r.line_range(text);
                s..=e
            })
            .collect();
        lines.sort_unstable();
        lines.dedup();
        lines
    }

    fn indent(&mut self, count: usize) {
        let loader = self.loader.clone();
        let lines = self.lines_of_selection();
        let doc = self.doc_mut();
        let unit = Tendril::from(doc.indent_style.as_str().repeat(count).as_str());
        let style = doc.indent_style;
        let tx = Transaction::change(
            &doc.text,
            lines.into_iter().filter_map(|line| {
                let l = doc.text.line(line);
                if l.chunks().all(|s| s.trim().is_empty()) {
                    return None;
                }
                let pos = doc.text.line_to_char(line);
                let indent = if let IndentStyle::Spaces(w) = style {
                    let offset = l.first_non_whitespace_char().unwrap_or(0) % w as usize;
                    unit.clone().split_off(offset)
                } else {
                    unit.clone()
                };
                Some((pos, pos, Some(indent)))
            }),
        );
        doc.apply(&tx, &loader);
    }

    fn unindent(&mut self, count: usize) {
        let loader = self.loader.clone();
        let lines = self.lines_of_selection();
        let doc = self.doc_mut();
        let tab_width = doc.tab_width;
        let indent_width = count * doc.indent_style.indent_width(tab_width);
        let mut changes = Vec::new();
        for line_idx in lines {
            let line = doc.text.line(line_idx);
            let (mut width, mut pos) = (0, 0);
            for ch in line.chars() {
                match ch {
                    ' ' => width += 1,
                    '\t' => width = (width / tab_width + 1) * tab_width,
                    _ => break,
                }
                pos += 1;
                if width >= indent_width {
                    break;
                }
            }
            if pos > 0 {
                let start = doc.text.line_to_char(line_idx);
                changes.push((start, start + pos, None));
            }
        }
        let tx = Transaction::change(&doc.text, changes.into_iter());
        doc.apply(&tx, &loader);
    }

    fn toggle_comments(&mut self) {
        let loader = self.loader.clone();
        let doc = self.doc_mut();
        let text = doc.text.slice(..);
        let cursor = doc.sel.primary().cursor(text);
        let byte = text.char_to_byte(cursor) as u32;
        let mut line_lang = None;
        let mut block_lang = None;
        if let Some(syntax) = &doc.syntax {
            for layer in syntax.layers_for_byte_range(byte, byte) {
                let lang = syntax.layer(layer).language;
                let cfg = loader.language(lang).config();
                if cfg.comment_tokens.is_some() {
                    line_lang = Some(lang);
                }
                if cfg.block_comment_tokens.is_some() {
                    block_lang = Some(lang);
                }
            }
        }
        let cfg = line_lang.or(block_lang).or(doc.language).map(|l| loader.language(l).config().clone());
        let cursor_line = text.char_to_line(cursor);
        let line_token: Option<String> = cfg.as_ref().and_then(|c| c.comment_tokens.as_ref()).and_then(|tokens| {
            comment::get_comment_token(text, tokens, cursor_line).or_else(|| tokens.first().map(|t| t.as_str())).map(str::to_owned)
        });
        let block_tokens = cfg.as_ref().and_then(|c| c.block_comment_tokens.clone());
        let tx = if line_token.is_some() || block_tokens.is_none() {
            comment::toggle_line_comments(&doc.text, &doc.sel, line_token.as_deref())
        } else {
            comment::toggle_block_comments(&doc.text, &doc.sel, block_tokens.as_deref().unwrap())
        };
        doc.apply(&tx, &loader);
    }

    fn search_regex(&self, pattern: &str) -> Result<srope::Regex, String> {
        let case_insensitive = !pattern.chars().any(char::is_uppercase);
        srope::RegexBuilder::new()
            .syntax(
                srope::Config::new()
                    .case_insensitive(case_insensitive)
                    .multi_line(true)
                    .crlf(self.doc().line_ending == LineEnding::Crlf),
            )
            .build(pattern)
            .map_err(|_| format!("invalid regex: {pattern}"))
    }

    pub fn search(&mut self, pattern: &str, backwards: bool) -> Result<(), String> {
        if pattern.is_empty() {
            self.last_search = None;
            return Ok(());
        }
        let regex = self.search_regex(pattern)?;
        self.last_search = Some(pattern.to_string());
        self.search_impl(&regex, backwards)
    }

    /// `status.search`: {pattern, index (1-based match under the primary selection, else 0), total}.
    pub fn search_status(&self) -> Value {
        let Some(p) = &self.last_search else { return Value::Null };
        let Ok(regex) = self.search_regex(p) else { return Value::Null };
        let doc = self.doc();
        let text = doc.text.slice(..);
        let prim = doc.sel.primary();
        let (mut index, mut total) = (0, 0);
        for m in regex.find_iter(text.regex_input()) {
            if m.start() == m.end() {
                continue;
            }
            total += 1;
            let (s, e) = (text.byte_to_char(m.start()), text.byte_to_char(m.end()));
            if index == 0 && s <= prim.from() && prim.to() <= e {
                index = total;
            }
            if total >= 99_999 {
                break;
            }
        }
        json!({"pattern": p, "index": index, "total": total})
    }

    /// Literal, case-sensitive replace. `all`: every match, one undo step. Otherwise the match under
    /// the primary selection (or the next one, wrapping), then select the following match.
    pub fn replace(&mut self, pattern: &str, with: &str, all: bool) -> Result<usize, String> {
        if pattern.is_empty() {
            return Err("nothing to replace".into());
        }
        let loader = self.loader.clone();
        let doc = self.doc_mut();
        doc.commit();
        let literal = |rope: &Rope| -> Vec<(usize, usize)> {
            let s = rope.to_string();
            s.match_indices(pattern).map(|(b, m)| (rope.byte_to_char(b), rope.byte_to_char(b + m.len()))).collect()
        };
        let matches = literal(&doc.text);
        if matches.is_empty() {
            return Err("no matches".into());
        }
        let n = if all {
            let tx = Transaction::change(&doc.text, matches.iter().map(|&(s, e)| (s, e, Some(with.into()))));
            doc.apply(&tx, &loader);
            matches.len()
        } else {
            let prim = doc.sel.primary();
            let (s, e) = matches
                .iter()
                .copied()
                .find(|&(s, e)| s <= prim.from() && prim.to() <= e)
                .or_else(|| matches.iter().copied().find(|&(s, _)| s >= prim.from()))
                .unwrap_or(matches[0]);
            let tx = Transaction::change(&doc.text, [(s, e, Some(with.into()))].into_iter());
            doc.apply(&tx, &loader);
            let after = s + with.chars().count();
            let next = literal(&doc.text);
            let range = match next.iter().find(|&&(s, _)| s >= after).or(next.first()) {
                Some(&(s, e)) => Range::new(s, e),
                None => Range::point(after.min(doc.text.len_chars())),
            };
            doc.set_selection(Selection::single(range.anchor, range.head));
            1
        };
        self.doc_mut().commit();
        self.ensure_cursor_in_view();
        Ok(n)
    }

    fn search_impl(&mut self, regex: &srope::Regex, backwards: bool) -> Result<(), String> {
        let doc = self.doc();
        let text = doc.text.slice(..);
        let primary = doc.sel.primary();
        let start = if backwards {
            text.char_to_byte(graphemes::ensure_grapheme_boundary_prev(text, primary.from()))
        } else {
            text.char_to_byte(graphemes::ensure_grapheme_boundary_next(text, primary.to()))
        };
        let mut wrapped = false;
        let mut mat = if backwards {
            regex.find_iter(text.regex_input_at_bytes(..start)).last()
        } else {
            regex.find(text.regex_input_at_bytes(start..))
        };
        if mat.is_none() {
            wrapped = true;
            mat = if backwards { regex.find_iter(text.regex_input_at_bytes(start..)).last() } else { regex.find(text.regex_input()) };
        }
        let Some(mat) = mat else { return Err("no matches".into()) };
        let (s, e) = (text.byte_to_char(mat.start()), text.byte_to_char(mat.end()));
        if e == 0 {
            return Ok(());
        }
        let range = Range::new(s, e).with_direction(primary.direction());
        let idx = doc.sel.primary_index();
        let sel = doc.sel.clone().replace(idx, range);
        self.doc_mut().set_selection(sel);
        if wrapped {
            self.set_msg(Level::Info, "wrapped around document");
        }
        Ok(())
    }

    fn search_next(&mut self, backwards: bool, count: usize) -> Result<(), String> {
        let Some(p) = self.last_search.clone() else { return Err("no search yet".into()) };
        let regex = self.search_regex(&p)?;
        for _ in 0..count {
            self.search_impl(&regex, backwards)?;
        }
        Ok(())
    }

    fn search_selection(&mut self) {
        let doc = self.doc();
        let text = doc.text.slice(..);
        let mut parts: Vec<String> = doc.sel.iter().map(|r| helix_core::regex::escape(&r.fragment(text))).collect();
        parts.sort();
        parts.dedup();
        let pattern = parts.join("|");
        self.set_msg(Level::Info, format!("search: {pattern}"));
        self.last_search = Some(pattern);
    }

    fn textobject(&mut self, objtype: TextObject, ch: char, count: usize) {
        let loader = self.loader.clone();
        let doc = self.doc_mut();
        let text = doc.text.slice(..);
        let syntax = doc.syntax.as_ref();
        let ts = |name: &str, r: Range| match syntax {
            Some(s) => textobject::textobject_treesitter(text, r, objtype, name, s, &loader, count),
            None => r,
        };
        let sel = doc.sel.clone().transform(|r| match ch {
            'w' => textobject::textobject_word(text, r, objtype, count, false),
            'W' => textobject::textobject_word(text, r, objtype, count, true),
            'p' => textobject::textobject_paragraph(text, r, objtype, count),
            't' => ts("class", r),
            'f' => ts("function", r),
            'a' => ts("parameter", r),
            'c' => ts("comment", r),
            'T' => ts("test", r),
            'e' => ts("entry", r),
            'x' => ts("xml-element", r),
            'm' => textobject::textobject_pair_surround_closest(syntax, text, r, objtype, count),
            c if !c.is_ascii_alphanumeric() => textobject::textobject_pair_surround(syntax, text, r, objtype, c, count),
            _ => r,
        });
        doc.set_selection(sel);
    }

    /// Run a named command. Returns Err(msg) for unknown names or failures (sent as a `msg`).
    pub fn cmd(&mut self, name: &str, count: usize) -> Result<(), String> {
        let count = count.max(1);
        let loader = self.loader.clone();
        let (name, arg) = match name.split_once(':') {
            Some((n, a)) => (n, Some(a)),
            None => (name, None),
        };
        let in_insert = self.mode == Mode::Insert;
        use Direction::*;
        match name {
            "move_char_left" => self.move_impl(movement::move_horizontally, Backward, count, Movement::Move),
            "move_char_right" => self.move_impl(movement::move_horizontally, Forward, count, Movement::Move),
            "move_line_up" => self.move_impl(movement::move_vertically, Backward, count, Movement::Move),
            "move_line_down" => self.move_impl(movement::move_vertically, Forward, count, Movement::Move),
            "extend_char_left" => self.move_impl(movement::move_horizontally, Backward, count, Movement::Extend),
            "extend_char_right" => self.move_impl(movement::move_horizontally, Forward, count, Movement::Extend),
            "extend_line_up" => self.move_impl(movement::move_vertically, Backward, count, Movement::Extend),
            "extend_line_down" => self.move_impl(movement::move_vertically, Forward, count, Movement::Extend),
            "move_next_word_start" => self.word_impl(movement::move_next_word_start, count),
            "move_prev_word_start" => self.word_impl(movement::move_prev_word_start, count),
            "move_next_word_end" => self.word_impl(movement::move_next_word_end, count),
            "move_prev_word_end" => self.word_impl(movement::move_prev_word_end, count),
            "move_next_long_word_start" => self.word_impl(movement::move_next_long_word_start, count),
            "move_prev_long_word_start" => self.word_impl(movement::move_prev_long_word_start, count),
            "move_next_long_word_end" => self.word_impl(movement::move_next_long_word_end, count),
            "goto_file_start" => self.put_cursor_each(|_, _| Some(0)),
            "goto_last_line" => {
                let line = self.doc().visible_lines().saturating_sub(1);
                self.put_cursor_each(move |text, _| Some(text.line_to_char(line)));
            }
            "goto_file_end" => self.put_cursor_each(|text, _| Some(text.len_chars())),
            "goto_line_start" => self.goto_line_start(),
            "goto_line_end" => self.put_cursor_each(|text, r| {
                let line = r.cursor_line(text);
                let start = text.line_to_char(line);
                Some(prev_grapheme_boundary(text, line_end_char_index(&text, line)).max(start))
            }),
            "goto_first_nonwhitespace" => self.put_cursor_each(|text, r| {
                let line = r.cursor_line(text);
                text.line(line).first_non_whitespace_char().map(|p| p + text.line_to_char(line))
            }),
            "page_up" => self.page(false, false, count),
            "page_down" => self.page(true, false, count),
            "half_page_up" => self.page(false, true, count),
            "half_page_down" => self.page(true, true, count),

            "select_all" => {
                let doc = self.doc_mut();
                let len = doc.text.len_chars();
                doc.set_selection(Selection::single(0, len));
            }
            "extend_line_below" | "extend_line_above" => {
                let below = name == "extend_line_below";
                let doc = self.doc_mut();
                let text = doc.text.slice(..);
                let sel = doc.sel.clone().transform(|range| {
                    let (sl, el) = range.line_range(text);
                    let start = text.line_to_char(sl);
                    let end = text.line_to_char((el + 1).min(text.len_lines()));
                    let full = range.from() == start && range.to() == end;
                    let n = if full { count } else { count - 1 };
                    let (a, h) = if below {
                        (start, text.line_to_char((el + n + 1).min(text.len_lines())))
                    } else {
                        (end, text.line_to_char(sl.saturating_sub(n)))
                    };
                    Range::new(a, h)
                });
                doc.set_selection(sel);
            }
            "expand_selection" => {
                let before = self.doc().sel.clone();
                if !self.with_syntax(object::expand_selection) {
                    return Err("no syntax tree for this file".into());
                }
                if self.doc().sel != before {
                    self.doc_mut().object_sels.push(before);
                }
            }
            "shrink_selection" => {
                let doc = self.doc_mut();
                if let Some(prev) = doc.object_sels.pop() {
                    if doc.sel.contains(&prev) {
                        doc.set_selection(prev);
                        return self.after_cmd(in_insert);
                    }
                    doc.object_sels.clear();
                }
                self.with_syntax(object::shrink_selection);
            }
            "select_next_sibling" => {
                self.with_syntax(object::select_next_sibling);
            }
            "select_prev_sibling" => {
                self.with_syntax(object::select_prev_sibling);
            }
            "collapse_selection" => {
                let doc = self.doc_mut();
                let text = doc.text.slice(..);
                let sel = doc.sel.clone().transform(|r| {
                    let p = r.cursor(text);
                    Range::new(p, p)
                });
                doc.set_selection(sel);
            }
            "flip_selections" => {
                let doc = self.doc_mut();
                let sel = doc.sel.clone().transform(|r| r.flip());
                doc.set_selection(sel);
            }
            "keep_primary_selection" => {
                let doc = self.doc_mut();
                let sel = doc.sel.clone().into_single();
                doc.set_selection(sel);
            }
            "match_brackets" => {
                let doc = self.doc_mut();
                let text = doc.text.slice(..);
                let syntax = doc.syntax.as_ref();
                let sel = doc.sel.clone().transform(|r| {
                    let pos = r.cursor(text);
                    let m = match syntax {
                        Some(s) => match_brackets::find_matching_bracket_fuzzy(s, text, pos),
                        None => match_brackets::find_matching_bracket_plaintext(text, pos),
                    };
                    m.map(|p| r.put_cursor(text, p, false)).unwrap_or(r)
                });
                doc.set_selection(sel);
            }
            "select_textobject_inner" | "select_textobject_around" => {
                let ch = arg.and_then(|a| a.chars().next()).ok_or_else(|| format!("{name} needs a char, e.g. {name}:("))?;
                let obj = if name == "select_textobject_inner" { TextObject::Inside } else { TextObject::Around };
                self.textobject(obj, ch, count);
            }

            "change_selection" => self.delete_selection(true),
            "delete_selection" => self.delete_selection(false),
            "yank" => {
                let n = self.yank();
                self.set_msg(Level::Info, format!("yanked {n} selection{}", if n == 1 { "" } else { "s" }));
            }
            "paste_after" => self.paste(true, count),
            "paste_before" => self.paste(false, count),
            "undo" | "redo" => {
                if in_insert {
                    self.normal_mode();
                }
                let undo = name == "undo";
                let ok = (0..count).all(|_| self.doc_mut().undo_redo(undo, &loader));
                if !ok {
                    self.set_msg(Level::Info, if undo { "already at oldest change" } else { "already at newest change" });
                }
            }
            "insert_mode" => self.insert_mode(),
            "append_mode" => self.append_mode(),
            "insert_at_line_start" => {
                self.put_cursor_each(|text, r| {
                    let line = r.cursor_line(text);
                    let start = text.line_to_char(line);
                    Some(text.line(line).first_non_whitespace_char().map(|p| p + start).unwrap_or(start))
                });
                self.insert_mode();
            }
            "insert_at_line_end" => {
                let doc = self.doc_mut();
                let text = doc.text.slice(..);
                let sel = doc.sel.clone().transform(|r| Range::point(line_end_char_index(&text, r.cursor_line(text))));
                doc.set_selection(sel);
                self.mode = Mode::Insert;
            }
            "open_below" => self.open_line(true, count),
            "open_above" => self.open_line(false, count),
            "normal_mode" => {
                self.normal_mode();
                // Esc in normal mode also drops extra cursors? Helix keeps them; we only collapse
                // multi-cursor state via `keep_primary_selection`.
            }
            "indent" => self.indent(count),
            "unindent" => self.unindent(count),
            "toggle_comments" => self.toggle_comments(),
            "search_next" => self.search_next(false, count)?,
            "search_prev" => self.search_next(true, count)?,
            "search_selection" => self.search_selection(),
            "goto_definition" => {
                self.set_msg(Level::Info, "goto definition needs LSP (later)");
            }
            _ => return Err(format!("unknown command {name}")),
        }
        self.after_cmd(in_insert)
    }

    fn after_cmd(&mut self, was_insert: bool) -> Result<(), String> {
        // Helix commits after each normal-mode command; insert mode accumulates until Esc.
        if self.mode == Mode::Normal && !was_insert {
            self.doc_mut().commit();
        }
        self.ensure_cursor_in_view();
        Ok(())
    }

    /// Put the cursor at (line, char offset in line). Collapses to one cursor.
    pub fn tap(&mut self, line: usize, char_col: usize) {
        let insert = self.mode == Mode::Insert;
        let doc = self.doc_mut();
        let text = doc.text.slice(..);
        let line = line.min(doc.visible_lines().saturating_sub(1));
        let start = text.line_to_char(line);
        let end = line_end_char_index(&text, line);
        let pos = graphemes::ensure_grapheme_boundary_prev(text, (start + char_col).min(end));
        let sel = if insert {
            Selection::point(pos)
        } else {
            Selection::single(pos, next_grapheme_boundary(text, pos).max(pos))
        };
        let doc = self.doc_mut();
        doc.set_selection(sel);
        doc.object_sels.clear();
        self.ensure_cursor_in_view();
    }

    /// `:` commands.
    /// `resolve(wire, write)` turns a wire path into an absolute path inside the root.
    pub fn command(&mut self, line: &str, resolve: &dyn Fn(&str, bool) -> Result<PathBuf, String>) -> Outcome {
        let mut out = Outcome::frame();
        let line = line.trim().trim_start_matches(':').trim();
        let (cmd, arg) = match line.split_once(char::is_whitespace) {
            Some((c, a)) => (c, a.trim()),
            None => (line, ""),
        };
        let path_arg = |a: &str, write: bool| -> Result<Option<PathBuf>, String> {
            if a.is_empty() {
                Ok(None)
            } else {
                resolve(a, write).map(Some)
            }
        };
        let res: Result<Option<String>, String> = (|| match cmd {
            "w" | "write" | "w!" | "write!" => {
                let p = self.save(cmd.ends_with('!'), path_arg(arg, true)?)?;
                out.saved.push(p.clone());
                Ok(Some(format!("saved {}", rel(&self.root, &p))))
            }
            "wq" | "x" | "wq!" | "x!" => {
                let p = self.save(cmd.ends_with('!'), path_arg(arg, true)?)?;
                out.saved.push(p);
                self.close(false)?;
                Ok(None)
            }
            "q" | "close" | "q!" | "close!" => {
                self.close(cmd.ends_with('!'))?;
                Ok(None)
            }
            "e" | "open" | "edit" => {
                let p = path_arg(arg, false)?.ok_or("usage: :e <project/path>")?;
                self.open(&p, None)?;
                Ok(None)
            }
            "reload" | "rl" => self.reload().map(Some),
            "log-open" => {
                // the server log as a scratch buffer: search, select and copy it like any text
                self.leave_insert();
                let lines = hxgo_common::serverlog::lines();
                let mut text = lines.join("\n");
                text.push('\n');
                let id = self.next_id;
                self.next_id += 1;
                let mut doc = Doc::new(id, None, Rope::from(text.as_str()), &self.loader);
                doc.mark_saved();
                let end = doc.text.len_chars().saturating_sub(1);
                doc.sel = Selection::point(doc.text.line_to_char(doc.text.char_to_line(end)));
                self.docs.push(doc);
                self.cur = self.docs.len() - 1;
                self.ensure_cursor_in_view();
                Ok(Some(format!("server log: last {} lines (:q closes it)", lines.len())))
            }
            "new" | "n" => {
                self.leave_insert();
                self.new_scratch();
                Ok(None)
            }
            "buffers" | "ls" => {
                let list = self.buffers().into_iter().map(|(_, n, m, c)| format!("{}{}{}", if c { "*" } else { "" }, n, if m { "+" } else { "" })).collect::<Vec<_>>().join("  ");
                Ok(Some(list))
            }
            "unwrapmd" | "unwrap-md" => self.unwrap_md().map(Some),
            "set" => Ok(None),
            "bn" | "bnext" | "bp" | "bprev" => {
                self.leave_insert();
                let n = self.docs.len();
                self.cur = if cmd.starts_with("bn") { (self.cur + 1) % n } else { (self.cur + n - 1) % n };
                Ok(None)
            }
            c if c.parse::<usize>().is_ok() => {
                self.leave_insert();
                let n: usize = c.parse().unwrap();
                self.goto_line(n.saturating_sub(1));
                Ok(None)
            }
            _ => Err(format!("unknown command :{cmd}")),
        })();
        match res {
            Ok(Some(m)) => out.msgs.push((Level::Info, m)),
            Ok(None) => {}
            Err(e) => out.msgs.push((Level::Error, e)),
        }
        self.ensure_cursor_in_view();
        out
    }
}

pub fn rel(root: &Path, abs: &Path) -> String {
    abs.strip_prefix(root).unwrap_or(abs).to_string_lossy().replace('\\', "/")
}

fn dedent(text: RopeSlice, range: &Range, tab_width: usize, indent_width: usize) -> Option<(usize, usize)> {
    let pos = range.cursor(text);
    let line_start = text.line_to_char(range.cursor_line(text));
    let frag: Cow<str> = text.slice(line_start..pos).into();
    if frag.is_empty() || !frag.chars().all(|c| c == ' ' || c == '\t') {
        return None;
    }
    if text.get_char(pos.saturating_sub(1)) == Some('\t') {
        return Some((prev_grapheme_boundary(text, pos), pos));
    }
    let width: usize = frag.chars().map(|c| if c == '\t' { tab_width } else { 1 }).sum();
    let mut drop = width % indent_width;
    if drop == 0 {
        drop = indent_width;
    }
    let mut start = pos;
    for c in frag.chars().rev().take(drop) {
        if c == ' ' {
            start -= 1;
        } else {
            break;
        }
    }
    Some((start, pos))
}

/// Leaving insert mode on a freshly opened, blank line removes its auto-indent (Helix behaviour).
fn try_restore_indent(doc: &mut Doc, loader: &Loader) {
    use helix_core::Operation;
    let text = doc.text.slice(..);
    let range = doc.sel.primary();
    let pos = range.cursor(text);
    let line = range.cursor_line(text);
    let line_end = line_end_char_index(&text, line);
    let fresh = match doc.changes.changes() {
        [Operation::Retain(mv), Operation::Insert(s), Operation::Retain(_)] => {
            let mut g = s.chars();
            mv + s.chars().count() == pos
                && g.next().is_some_and(|c| c == '\n' || c == '\r')
                && s.chars().skip(1).all(char::is_whitespace)
                && pos == line_end
        }
        _ => false,
    };
    if fresh {
        let start = text.line_to_char(line);
        if start < pos {
            let tx = Transaction::change(&doc.text, [(start, pos, None)].into_iter());
            doc.apply(&tx, loader);
        }
    }
}

fn completion_kind(k: Option<u64>) -> &'static str {
    match k {
        Some(2) | Some(3) | Some(4) => "function",
        Some(5) | Some(10) => "property",
        Some(6) => "variable",
        Some(7) | Some(8) | Some(22) | Some(25) => "type",
        Some(9) => "namespace",
        Some(13) | Some(20) | Some(21) => "constant",
        Some(14) => "keyword",
        Some(15) => "snippet",
        Some(17) => "file",
        _ => "text",
    }
}
