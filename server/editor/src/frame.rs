//! Render the editor state into a `frame` (PROTOCOL.md section 1). Columns are UTF-16 units.
use crate::engine::{rel, Editor, Mode};
use crate::lang;
use helix_core::{line_ending::line_end_char_index, RopeSlice};
use serde_json::{json, Value};

/// Lines sent beyond `rows` so client-side wrapping can fill the screen.
pub const EXTRA_LINES: usize = 8;

fn u16_len(s: RopeSlice) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// UTF-16 column of `char_idx` (absolute) on `line`.
fn col16(text: RopeSlice, line: usize, char_idx: usize) -> usize {
    let start = text.line_to_char(line);
    u16_len(text.slice(start..char_idx.max(start)))
}

/// Char offset within `line` for a UTF-16 column from the client.
pub fn char_col_from_u16(text: RopeSlice, line: usize, col: usize) -> usize {
    let line = line.min(text.len_lines().saturating_sub(1));
    let mut acc = 0;
    for (i, c) in text.line(line).chars().enumerate() {
        if acc >= col || c == '\n' || c == '\r' {
            return i;
        }
        acc += c.len_utf16();
    }
    text.line(line).len_chars()
}

/// Highlight spans (char ranges, class) intersecting [start_char, end_char).
fn highlights(ed: &Editor, start_char: usize, end_char: usize) -> Vec<(usize, usize, &'static str)> {
    let doc = ed.doc();
    let Some(syntax) = doc.syntax.as_ref() else { return Vec::new() };
    let text = doc.text.slice(..);
    let (sb, eb) = (text.char_to_byte(start_char) as u32, text.char_to_byte(end_char) as u32);
    let mut hl = syntax.highlighter(text, &ed.loader, sb..eb);
    let mut spans = Vec::new();
    // Stack of classes for the active highlights (None for scopes we don't render).
    let mut stack: Vec<Option<&'static str>> = Vec::new();
    let mut pos = sb;
    let cur = |stack: &Vec<Option<&'static str>>| stack.iter().rev().find_map(|c| *c);
    loop {
        let next = hl.next_event_offset();
        let stop = next == u32::MAX || next >= eb;
        let upto = if stop { eb } else { next };
        if upto > pos {
            if let Some(c) = cur(&stack) {
                spans.push((pos, upto, c));
            }
            pos = upto;
        }
        if stop {
            break;
        }
        let (ev, active) = hl.advance();
        let new: Vec<Option<&'static str>> = active.map(|h| lang::class_of(h.idx())).collect();
        match ev {
            helix_core::syntax::HighlightEvent::Refresh => stack = new,
            helix_core::syntax::HighlightEvent::Push => stack.extend(new),
        }
    }
    // bytes -> chars, merging adjacent spans of the same class.
    let mut out: Vec<(usize, usize, &'static str)> = Vec::with_capacity(spans.len());
    for (s, e, c) in spans {
        let s = text.byte_to_char(text.floor_char_boundary(s as usize));
        let e = text.byte_to_char(text.ceil_char_boundary(e as usize));
        if s >= e {
            continue;
        }
        match out.last_mut() {
            Some(last) if last.1 == s && last.2 == c => last.1 = e,
            _ => out.push((s, e, c)),
        }
    }
    out
}

trait Bounds {
    fn floor_char_boundary(&self, b: usize) -> usize;
    fn ceil_char_boundary(&self, b: usize) -> usize;
}
impl Bounds for RopeSlice<'_> {
    fn floor_char_boundary(&self, b: usize) -> usize {
        let b = b.min(self.len_bytes());
        self.char_to_byte(self.byte_to_char(b))
    }
    fn ceil_char_boundary(&self, b: usize) -> usize {
        let b = b.min(self.len_bytes());
        let f = self.floor_char_boundary(b);
        if f == b {
            b
        } else {
            self.char_to_byte(self.byte_to_char(b) + 1)
        }
    }
}

/// Human name for the syntax node covering the primary selection.
fn node_name(ed: &Editor) -> String {
    let doc = ed.doc();
    let text = doc.text.slice(..);
    let r = doc.sel.primary();
    if r.len() <= 1 {
        return String::new();
    }
    let (sl, el) = r.line_range(text);
    let ls = text.line_to_char(sl);
    let le = text.line_to_char((el + 1).min(text.len_lines()));
    if r.from() == ls && r.to() == le {
        let n = el - sl + 1;
        return if n == 1 { "line".into() } else { format!("{n} lines") };
    }
    let Some(syntax) = doc.syntax.as_ref() else { return String::new() };
    let (fb, tb) = (text.char_to_byte(r.from()) as u32, text.char_to_byte(r.to()) as u32);
    let Some(node) = syntax.descendant_for_byte_range(fb, tb) else { return String::new() };
    // Only name it when the selection is exactly a node.
    if node.start_byte() != fb || node.end_byte() != tb {
        return String::new();
    }
    pretty_kind(node.kind())
}

pub fn pretty_kind(kind: &str) -> String {
    match kind {
        "macro_invocation" => return "macro call".into(),
        "call_expression" | "call" => return "call".into(),
        "string_literal" | "raw_string_literal" | "string" | "template_string" => return "string".into(),
        "function_item" | "function_declaration" | "function_definition" | "method_definition" => return "function".into(),
        "identifier" => return "identifier".into(),
        _ => {}
    }
    let mut k = kind;
    for suffix in ["_expression", "_literal", "_statement", "_item", "_declaration", "_definition", "_clause"] {
        if let Some(s) = k.strip_suffix(suffix) {
            k = s;
            break;
        }
    }
    k.replace('_', " ")
}

pub fn render(ed: &Editor, ack: u64) -> Value {
    let doc = ed.doc();
    let text = doc.text.slice(..);
    let nlines = doc.visible_lines();
    let top = doc.top.min(nlines.saturating_sub(1));
    let bottom = (top + ed.rows + EXTRA_LINES).min(nlines);
    let start_char = text.line_to_char(top);
    let end_char = text.line_to_char(bottom.min(text.len_lines()));
    let hl = highlights(ed, start_char, end_char);

    let mut hi = 0;
    let mut lines = Vec::with_capacity(bottom - top);
    for n in top..bottom {
        let ls = text.line_to_char(n);
        let le = line_end_char_index(&text, n);
        let line_text: String = text.slice(ls..le).into();
        while hi < hl.len() && hl[hi].1 <= ls {
            hi += 1;
        }
        let mut spans = Vec::new();
        let mut j = hi;
        while j < hl.len() && hl[j].0 < le {
            let (s, e, c) = hl[j];
            let (s, e) = (s.max(ls), e.min(le));
            if s < e {
                spans.push(json!([col16(text, n, s), col16(text, n, e), c]));
            }
            j += 1;
        }
        let diff = doc.diff.get(n).copied().flatten().map(|d| d.as_str());
        // Worst severity among diagnostics touching this line.
        let next = text.line_to_char((n + 1).min(text.len_lines()));
        let diag = doc
            .diags
            .iter()
            .filter(|d| d.from < next.max(ls + 1) && d.to.max(d.from + 1) > ls)
            .min_by_key(|d| d.sev)
            .map(|d| d.sev_str());
        lines.push(json!({"n": n, "text": line_text, "hl": spans, "diff": diff, "diag": diag}));
    }

    let mut sels = Vec::new();
    let mut cursors = Vec::new();
    let primary = doc.sel.primary_index();
    for (i, r) in doc.sel.iter().enumerate() {
        let (from, to) = (r.from(), r.to());
        if from < to && to > start_char && from < end_char {
            let (fl, tl) = (text.char_to_line(from).max(top), text.char_to_line(to.saturating_sub(1)).min(bottom.saturating_sub(1)));
            for l in fl..=tl {
                let ls = text.line_to_char(l);
                let le = line_end_char_index(&text, l);
                let next = text.line_to_char((l + 1).min(text.len_lines()));
                let (s, e) = (from.max(ls), to.min(next));
                if s >= e {
                    continue;
                }
                let fcol = col16(text, l, s.min(le));
                let tcol = if e > le { u16_len(text.slice(ls..le)) + 1 } else { col16(text, l, e) };
                sels.push(json!({"l": l, "from": fcol, "to": tcol}));
            }
        }
        let c = r.cursor(text);
        let cl = text.char_to_line(c);
        if cl >= top && cl < bottom.max(top + 1) {
            cursors.push(json!({"l": cl, "c": col16(text, cl, c), "primary": i == primary}));
        }
    }

    // Diagnostics in the viewport, one entry per diagnostic on its first line (multi-line ones
    // run to the end of that line).
    let mut diags = Vec::new();
    for d in &doc.diags {
        let l = text.char_to_line(d.from.min(text.len_chars()));
        if l < top || l >= bottom {
            continue;
        }
        let le = line_end_char_index(&text, l);
        let to = if text.char_to_line(d.to.min(text.len_chars())) == l { d.to.min(le) } else { le };
        diags.push(json!({"l": l, "from": col16(text, l, d.from.min(le)), "to": col16(text, l, to.max(d.from).min(le)),
                          "sev": d.sev_str(), "msg": d.msg}));
    }
    let count = |sev: u8| doc.diags.iter().filter(|d| d.sev == sev).count();
    let pc = doc.sel.primary().cursor(text);
    // Message of the diagnostic under the cursor, else the worst one on the cursor line.
    let pl0 = text.char_to_line(pc);
    let under = doc
        .diags
        .iter()
        .filter(|d| d.from <= pc && pc <= d.to)
        .min_by_key(|d| d.sev)
        .or_else(|| doc.diags.iter().filter(|d| text.char_to_line(d.from.min(text.len_chars())) == pl0).min_by_key(|d| d.sev))
        .map(|d| d.msg.as_str())
        .unwrap_or("");
    let pl = text.char_to_line(pc);
    let pos = format!("{}:{}", pl + 1, col16(text, pl, pc) + 1);
    let (path, project) = match &doc.path {
        Some(p) => {
            let r = rel(&ed.root, p);
            let project = r.split('/').next().unwrap_or("").to_string();
            (Value::String(r), Value::String(project))
        }
        None => (Value::Null, Value::Null),
    };
    let lang = doc.language.map(|l| ed.loader.language(l).config().language_id.clone());
    json!({
        "t": "frame",
        "ack": ack,
        "doc": {"id": doc.id, "rev": doc.rev, "path": path, "name": doc.name(), "project": project,
                "modified": doc.is_modified(), "lang": lang, "lines": nlines},
        "mode": if ed.mode == Mode::Insert { "insert" } else { "normal" },
        "top": top,
        "lines": lines,
        "sels": sels,
        "cursors": cursors,
        "status": {"pos": pos, "sel": node_name(ed), "sels": doc.sel.len(),
                   "msg": ed.msg.as_ref().map(|m| m.1.as_str()).unwrap_or(""),
                   "diag": under, "diags": {"e": count(1), "w": count(2)}, "lsp": ed.lsp_status(), "search": ed.search_status()},
        "diags": diags,
    })
}
