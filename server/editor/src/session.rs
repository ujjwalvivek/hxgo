//! Editor session persistence: open buffers (with unsaved edits), selections, scroll, mode and
//! the active buffer are written to `<data>/editor-session.json` (`HXGO_DATA`, else
//! `%LOCALAPPDATA%\hxgo`, else `<root>/.hxgo`, the same data dir services uses) and restored at startup,
//! so a server restart (or a reboot) puts the phone back exactly where it was.
//!
//! Undo history is not persisted. A restored buffer with unsaved edits gets them back as one
//! change on top of the file on disk, so `u` returns to the saved version.
use crate::engine::{Editor, Mode};
use helix_core::{Range, Rope, Selection, SmallVec};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const VERSION: u32 = 1;

#[derive(Serialize, Deserialize, PartialEq)]
pub struct Session {
    v: u32,
    cur: usize,
    insert: bool,
    register: Vec<String>,
    last_search: Option<String>,
    docs: Vec<DocState>,
    /// Last applied input/key seq per client, saved with the text it produced so a replay
    /// after a server restart is applied exactly once.
    #[serde(default)]
    acks: HashMap<String, u64>,
}

#[derive(Serialize, Deserialize, PartialEq)]
struct DocState {
    /// Wire path ("project/rel/path"), None for a scratch buffer.
    path: Option<String>,
    /// Full text when the buffer has unsaved edits (or is a non-empty scratch buffer).
    text: Option<String>,
    /// (anchor, head) char offsets.
    sel: Vec<(usize, usize)>,
    primary: usize,
    top: usize,
}

pub fn file(root: &Path) -> PathBuf {
    // Tests run with throwaway roots and must never touch the real session file.
    if cfg!(test) {
        return root.join(".hxgo").join("editor-session.json");
    }
    let data = std::env::var_os("HXGO_DATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("hxgo")))
        .unwrap_or_else(|| root.join(".hxgo"));
    data.join("editor-session.json")
}

impl Session {
    pub fn capture(ed: &Editor) -> Session {
        let docs = ed
            .docs
            .iter()
            .map(|d| {
                let path = d.path.as_deref().map(|p| crate::engine::rel(&ed.root, p));
                let keep_text = d.is_modified() || (d.path.is_none() && d.text.len_chars() > 1);
                DocState {
                    path,
                    text: keep_text.then(|| d.text.to_string()),
                    sel: d.sel.iter().map(|r| (r.anchor, r.head)).collect(),
                    primary: d.sel.primary_index(),
                    top: d.top,
                }
            })
            .collect();
        let (register, last_search) = ed.registers();
        Session { v: VERSION, cur: ed.cur, insert: ed.mode == Mode::Insert, register, last_search, docs, acks: HashMap::new() }
    }

    pub fn with_acks(mut self, acks: HashMap<String, u64>) -> Self {
        self.acks = acks;
        self
    }

    pub fn acks(&self) -> HashMap<String, u64> {
        self.acks.clone()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn load(root: &Path) -> Option<Session> {
        let s: Session = serde_json::from_slice(&std::fs::read(file(root)).ok()?).ok()?;
        (s.v == VERSION).then_some(s)
    }

    /// Restore into a fresh editor. `resolve` turns a wire path into an absolute one (safe_path).
    /// Returns warnings (files gone, changed on disk under unsaved edits).
    pub fn restore(self, ed: &mut Editor, resolve: &dyn Fn(&str) -> Option<PathBuf>) -> Vec<String> {
        let mut warnings = Vec::new();
        let mut restored = 0usize;
        let mut cur = None;
        for (i, d) in self.docs.into_iter().enumerate() {
            let abs = match &d.path {
                Some(p) => match resolve(p) {
                    Some(a) => Some(a),
                    None => {
                        warnings.push(format!("could not reopen {p}"));
                        continue;
                    }
                },
                None => None,
            };
            if abs.is_none() && d.text.is_none() {
                continue; // empty scratch: nothing worth keeping
            }
            if let Some(a) = &abs {
                if d.text.is_none() && !a.exists() {
                    warnings.push(format!("{} no longer exists", d.path.as_deref().unwrap_or("")));
                    continue;
                }
            }
            let ranges: SmallVec<[Range; 1]> = d.sel.iter().map(|&(a, h)| Range::new(a, h)).collect();
            let sel = (!ranges.is_empty()).then(|| Selection::new(ranges, d.primary.min(d.sel.len() - 1)));
            ed.restore_doc(abs, d.text.map(|t| Rope::from(t.as_str())), sel, d.top);
            if i == self.cur {
                cur = Some(restored);
            }
            restored += 1;
        }
        ed.finish_restore(cur, self.insert, self.register, self.last_search);
        warnings
    }
}

/// Write atomically (tmp + rename) so a crash mid-write never leaves a broken session.
pub fn save(root: &Path, json: &str) -> std::io::Result<()> {
    let f = file(root);
    if let Some(dir) = f.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = f.with_extension("json.tmp");
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, &f)
}
