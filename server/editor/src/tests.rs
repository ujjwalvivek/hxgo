//! Engine tests. Highlighting tests need built grammars: set HXGO_TEST_RUNTIME to a runtime
//! dir prepared with `hxgo-grammars <dir> rust` (they are skipped otherwise).
use super::*;
use crate::engine::{Editor, Mode};
use serde_json::Value;
use std::path::Path;

fn runtime() -> PathBuf {
    std::env::var_os("HXGO_TEST_RUNTIME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("runtime"))
}

fn has_rust() -> bool {
    runtime().join("grammars").read_dir().map(|d| d.flatten().any(|e| e.file_name().to_string_lossy().starts_with("rust."))).unwrap_or(false)
}

struct Fx {
    _dir: TempDir,
    root: PathBuf,
    ed: Editor,
}

struct TempDir(PathBuf);
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fixture(name: &str, content: &str) -> Fx {
    static N: AtomicU64 = AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!("hxgo-test-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(root.join("proj")).unwrap();
    std::fs::write(root.join("proj").join(name), content).unwrap();
    let loader = lang::init(&runtime());
    let mut ed = Editor::new(loader, root.clone());
    ed.set_viewport(20, 40);
    ed.open(&root.join("proj").join(name), None).unwrap();
    Fx { _dir: TempDir(root.clone()), root, ed }
}

fn text(ed: &Editor) -> String {
    ed.doc().text.to_string()
}

fn sel_text(ed: &Editor) -> String {
    let d = ed.doc();
    d.sel.primary().fragment(d.text.slice(..)).into_owned()
}

fn run(ed: &mut Editor, cmds: &[&str]) {
    for c in cmds {
        ed.cmd(c, 1).unwrap_or_else(|e| panic!("{c}: {e}"));
    }
}

const RS: &str = "fn main() {\n    let x = foo(1, 2);\n    println!(\"hi {}\", x);\n}\n";

#[test]
fn word_motion_selects_word_like_helix() {
    let mut f = fixture("a.txt", "hello world foo\n");
    run(&mut f.ed, &["move_next_word_start"]);
    assert_eq!(sel_text(&f.ed), "hello ");
    run(&mut f.ed, &["move_next_word_start"]);
    assert_eq!(sel_text(&f.ed), "world ");
    run(&mut f.ed, &["move_prev_word_start"]);
    assert!(sel_text(&f.ed).starts_with("world"));
}

#[test]
fn line_select_delete_undo_redo() {
    let mut f = fixture("a.txt", "one\ntwo\nthree\n");
    run(&mut f.ed, &["move_line_down", "extend_line_below"]);
    assert_eq!(sel_text(&f.ed), "two\n");
    run(&mut f.ed, &["extend_line_below"]);
    assert_eq!(sel_text(&f.ed), "two\nthree\n");
    run(&mut f.ed, &["delete_selection"]);
    assert_eq!(text(&f.ed), "one\n");
    assert!(f.ed.doc().is_modified());
    run(&mut f.ed, &["undo"]);
    assert_eq!(text(&f.ed), "one\ntwo\nthree\n");
    assert!(!f.ed.doc().is_modified());
    run(&mut f.ed, &["redo"]);
    assert_eq!(text(&f.ed), "one\n");
    // paste back the yanked lines (linewise paste goes below)
    run(&mut f.ed, &["paste_after"]);
    assert_eq!(text(&f.ed), "one\ntwo\nthree\n");
}

#[test]
fn insert_typing_is_one_undo_step() {
    let mut f = fixture("a.txt", "ab\n");
    run(&mut f.ed, &["insert_mode"]);
    assert_eq!(f.ed.mode, Mode::Insert);
    f.ed.input("x");
    f.ed.input("yz");
    f.ed.key("Backspace").unwrap();
    assert_eq!(text(&f.ed), "xyab\n");
    run(&mut f.ed, &["normal_mode"]);
    assert_eq!(f.ed.mode, Mode::Normal);
    run(&mut f.ed, &["undo"]);
    assert_eq!(text(&f.ed), "ab\n");
}

#[test]
fn append_and_line_end() {
    let mut f = fixture("a.txt", "ab\ncd\n");
    run(&mut f.ed, &["insert_at_line_end"]);
    f.ed.input("!");
    run(&mut f.ed, &["normal_mode", "goto_line_start", "move_line_down", "append_mode"]);
    f.ed.input("?");
    run(&mut f.ed, &["normal_mode"]);
    assert_eq!(text(&f.ed), "ab!\nc?d\n");
}

#[test]
fn change_selection_enters_insert() {
    let mut f = fixture("a.txt", "hello world\n");
    run(&mut f.ed, &["move_next_word_start", "change_selection"]);
    assert_eq!(f.ed.mode, Mode::Insert);
    f.ed.input("bye ");
    run(&mut f.ed, &["normal_mode"]);
    assert_eq!(text(&f.ed), "bye world\n");
}

#[test]
fn textobjects_and_brackets() {
    let mut f = fixture("a.txt", "call(alpha, beta)\n");
    f.ed.tap(0, 7);
    run(&mut f.ed, &["select_textobject_inner:("]);
    assert_eq!(sel_text(&f.ed), "alpha, beta");
    run(&mut f.ed, &["select_textobject_around:("]);
    assert_eq!(sel_text(&f.ed), "(alpha, beta)");
    f.ed.tap(0, 4);
    run(&mut f.ed, &["match_brackets"]);
    let d = f.ed.doc();
    assert_eq!(d.sel.primary().cursor(d.text.slice(..)), 16);
}

#[test]
fn search_and_search_next() {
    let mut f = fixture("a.txt", "foo bar foo baz foo\n");
    f.ed.search("foo", false).unwrap();
    assert_eq!(f.ed.doc().sel.primary().from(), 8);
    run(&mut f.ed, &["search_next"]);
    assert_eq!(f.ed.doc().sel.primary().from(), 16);
    run(&mut f.ed, &["search_next"]);
    assert_eq!(f.ed.doc().sel.primary().from(), 0, "wraps");
    run(&mut f.ed, &["search_prev"]);
    assert_eq!(f.ed.doc().sel.primary().from(), 16);
    assert!(f.ed.search("(", false).is_err());
}

#[test]
fn indent_unindent_comment() {
    let mut f = fixture("a.py", "x = 1\ny = 2\n");
    run(&mut f.ed, &["extend_line_below", "extend_line_below", "indent"]);
    assert_eq!(text(&f.ed), "    x = 1\n    y = 2\n");
    run(&mut f.ed, &["unindent"]);
    assert_eq!(text(&f.ed), "x = 1\ny = 2\n");
    run(&mut f.ed, &["toggle_comments"]);
    assert_eq!(text(&f.ed), "# x = 1\n# y = 2\n");
    run(&mut f.ed, &["toggle_comments"]);
    assert_eq!(text(&f.ed), "x = 1\ny = 2\n");
}

#[test]
fn save_and_commands() {
    let mut f = fixture("a.txt", "a\n");
    run(&mut f.ed, &["insert_mode"]);
    f.ed.input("z");
    let root = f.root.clone();
    let out = f.ed.command("w", &|p, _| Ok(root.join(p)));
    assert_eq!(out.saved.len(), 1, "{:?}", out.msgs);
    assert_eq!(f.ed.mode, Mode::Normal, ":w leaves insert mode");
    assert_eq!(std::fs::read_to_string(f.root.join("proj/a.txt")).unwrap(), "za\n");
    assert!(!f.ed.doc().is_modified());
    let out = f.ed.command("e proj/new.rs", &|p, _| Ok(root.join(p)));
    assert!(out.msgs.is_empty(), "{:?}", out.msgs);
    assert_eq!(f.ed.docs.len(), 2);
    let out = f.ed.command("2", &|_, _| Err("no".into()));
    assert!(out.msgs.is_empty());
    let out = f.ed.command("nope", &|_, _| Err("no".into()));
    assert_eq!(out.msgs[0].0, Level::Error);
    let out = f.ed.command("q", &|_, _| Err("no".into()));
    assert!(out.msgs.is_empty());
    assert_eq!(f.ed.docs.len(), 1);
}

#[test]
fn reload_on_disk_change() {
    let mut f = fixture("a.txt", "old\n");
    let p = f.root.join("proj/a.txt");
    std::fs::write(&p, "new text\n").unwrap();
    let out = f.ed.on_disk_change(std::slice::from_ref(&p));
    assert!(out.frame);
    assert_eq!(text(&f.ed), "new text\n");
    // modified buffer: warn instead of clobbering
    run(&mut f.ed, &["insert_mode"]);
    f.ed.input("!");
    run(&mut f.ed, &["normal_mode"]);
    std::fs::write(&p, "other\n").unwrap();
    let out = f.ed.on_disk_change(std::slice::from_ref(&p));
    assert_eq!(out.msgs[0].0, Level::Warn);
    assert_eq!(text(&f.ed), "!new text\n");
}

#[test]
fn unwrapmd_joins_prose_in_the_file_or_the_selection() {
    let none = |_: &str, _: bool| -> Result<std::path::PathBuf, String> { Err("no".into()) };
    // a Markdown file with no selection: the whole buffer, one undoable change
    let mut f = fixture("notes.md", "# Title\n\none\ntwo\n\n- a\n- b\n");
    let out = f.ed.command("unwrapmd", &none);
    assert!(out.msgs[0].1.starts_with("unwrapped"), "{:?}", out.msgs);
    assert_eq!(text(&f.ed), "# Title\n\none two\n\n- a\n- b\n");
    run(&mut f.ed, &["undo"]);
    assert_eq!(text(&f.ed), "# Title\n\none\ntwo\n\n- a\n- b\n");
    // anything else needs a selection
    let mut g = fixture("a.txt", "one\ntwo\nthree\n");
    let out = g.ed.command("unwrapmd", &none);
    assert_eq!(out.msgs[0].0, Level::Error);
    run(&mut g.ed, &["extend_line_below", "extend_line_below"]);
    let out = g.ed.command("unwrap-md", &none);
    assert!(out.msgs[0].1.starts_with("unwrapped"), "{:?}", out.msgs);
    assert_eq!(text(&g.ed), "one two\nthree\n");
}

#[test]
fn save_refuses_a_file_another_editor_changed() {
    // helide-web (or anything else) saved the file after hxgo read it: :w must not overwrite
    // their version, :w! does, and :reload takes theirs instead.
    let mut f = fixture("a.txt", "mine\n");
    let p = f.root.join("proj/a.txt");
    run(&mut f.ed, &["insert_mode"]);
    f.ed.input("+");
    run(&mut f.ed, &["normal_mode"]);
    std::fs::write(&p, "theirs\n").unwrap();
    // a later mtime, whatever the filesystem's clock resolution
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    std::fs::File::options().write(true).open(&p).unwrap().set_modified(later).unwrap();
    let root = f.root.clone();
    let out = f.ed.command("w", &|q, _| Ok(root.join(q)));
    assert!(out.saved.is_empty());
    assert_eq!(out.msgs[0].0, Level::Error);
    assert!(out.msgs[0].1.contains("changed on disk since it was opened"), "{:?}", out.msgs);
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "theirs\n");
    let out = f.ed.command("w!", &|q, _| Ok(root.join(q)));
    assert_eq!(out.saved.len(), 1, "{:?}", out.msgs);
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "+mine\n");
}

#[test]
fn frame_utf16_columns_and_selection_eol() {
    let mut f = fixture("a.txt", "a😀b\nnext\n");
    f.ed.tap(0, 2); // char 2 is 'b', utf-16 col 3
    let fr = frame::render(&f.ed, 0);
    assert_eq!(fr["cursors"][0]["c"], 3);
    assert_eq!(fr["status"]["pos"], "1:4");
    run(&mut f.ed, &["extend_line_below"]);
    let fr = frame::render(&f.ed, 7);
    assert_eq!(fr["ack"], 7);
    assert_eq!(fr["sels"][0], serde_json::json!({"l":0,"from":0,"to":5}));
    assert_eq!(fr["status"]["sel"], "line");
    assert_eq!(fr["doc"]["lines"], 2, "trailing newline adds no visible line");
    assert_eq!(fr["doc"]["path"], "proj/a.txt");
    assert_eq!(fr["doc"]["project"], "proj");
    assert_eq!(frame::char_col_from_u16(f.ed.doc().text.slice(..), 0, 3), 2);
}

#[test]
fn viewport_scrolls_with_cursor() {
    let content: String = (0..200).map(|i| format!("line {i}\n")).collect();
    let mut f = fixture("a.txt", &content);
    f.ed.set_viewport(10, 40);
    f.ed.cmd("move_line_down", 50).unwrap();
    let top = f.ed.doc().top;
    assert!(top > 40 && top <= 50, "top {top}");
    let fr = frame::render(&f.ed, 0);
    assert_eq!(fr["lines"].as_array().unwrap().len(), 10 + frame::EXTRA_LINES);
    run(&mut f.ed, &["goto_last_line"]);
    let fr = frame::render(&f.ed, 0);
    assert_eq!(fr["cursors"][0]["l"], 199);
    run(&mut f.ed, &["goto_file_start"]);
    assert_eq!(f.ed.doc().top, 0);
    f.ed.scroll_to(30);
    f.ed.ensure_cursor_in_view();
    assert_eq!(f.ed.doc().top, 30, "scroll keeps the client's top");
    f.ed.ensure_cursor_in_view();
    assert_eq!(f.ed.doc().top, 30, "and keeps it while the cursor stays put");
    f.ed.scroll_to(60);
    run(&mut f.ed, &["move_line_down"]);
    assert_eq!(f.ed.doc().top, 0, "a cursor move snaps back to the cursor");
}

#[test]
fn gutter_diff_against_head() {
    let mut f = fixture("a.txt", "one\ntwo\nthree\n");
    let dir = f.root.join("proj");
    let git = |args: &[&str]| {
        std::process::Command::new("git").args(args).current_dir(&dir).output().unwrap();
    };
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-qm", "init"]);
    // reopening after the commit computes marks synchronously: nothing changed yet
    let p = f.root.join("proj/a.txt");
    f.ed.command("q", &|_, _| Err("no".into()));
    f.ed.open(&p, None).unwrap();
    assert!(f.ed.doc().diff.iter().all(|d| d.is_none()) && !f.ed.doc().diff.is_empty());
    run(&mut f.ed, &["move_line_down", "insert_mode"]);
    f.ed.input("X");
    run(&mut f.ed, &["normal_mode"]);
    f.ed.doc_mut().refresh_diff();
    let fr = frame::render(&f.ed, 0);
    assert_eq!(fr["lines"][0]["diff"], Value::Null);
    assert_eq!(fr["lines"][1]["diff"], "mod");
}

// ---- tree-sitter (needs grammars) ----

#[test]
fn rust_highlight_and_expand() {
    if !has_rust() {
        eprintln!("skipping: no rust grammar in {}", runtime().display());
        return;
    }
    let mut f = fixture("main.rs", RS);
    let fr = frame::render(&f.ed, 0);
    assert_eq!(fr["doc"]["lang"], "rust");
    let hl = &fr["lines"][0]["hl"];
    assert_eq!(hl[0], serde_json::json!([0, 2, "keyword"]), "{hl}");
    assert!(hl.as_array().unwrap().iter().any(|s| s[2] == "function"), "{hl}");
    let l2 = &fr["lines"][2]["hl"];
    assert!(l2.as_array().unwrap().iter().any(|s| s[2] == "macro"), "{l2}");
    assert!(l2.as_array().unwrap().iter().any(|s| s[2] == "string"), "{l2}");

    // cursor on `1` inside foo(1, 2): expand grows through the syntax tree
    f.ed.tap(1, 16);
    assert_eq!(sel_text(&f.ed), "1");
    run(&mut f.ed, &["expand_selection"]);
    assert_eq!(sel_text(&f.ed), "(1, 2)");
    assert_eq!(frame::render(&f.ed, 0)["status"]["sel"], "arguments");
    run(&mut f.ed, &["expand_selection"]);
    assert_eq!(sel_text(&f.ed), "foo(1, 2)");
    assert_eq!(frame::render(&f.ed, 0)["status"]["sel"], "call");
    run(&mut f.ed, &["shrink_selection"]);
    assert_eq!(sel_text(&f.ed), "(1, 2)");

    // maf selects the whole function
    f.ed.tap(1, 6);
    run(&mut f.ed, &["select_textobject_around:f"]);
    assert!(sel_text(&f.ed).starts_with("fn main()"), "{:?}", sel_text(&f.ed));
}

#[test]
fn rust_newline_indent_and_open_below() {
    if !has_rust() {
        return;
    }
    let mut f = fixture("main.rs", "fn main() {\n}\n");
    f.ed.tap(0, 11);
    run(&mut f.ed, &["insert_mode"]);
    f.ed.key("Enter").unwrap();
    f.ed.input("let a = 1;");
    run(&mut f.ed, &["normal_mode"]);
    assert_eq!(text(&f.ed), "fn main() {\n    let a = 1;\n}\n");
    run(&mut f.ed, &["open_below"]);
    f.ed.input("b();");
    run(&mut f.ed, &["normal_mode"]);
    assert_eq!(text(&f.ed), "fn main() {\n    let a = 1;\n    b();\n}\n");
    // auto-pair on a single typed bracket
    run(&mut f.ed, &["open_below"]);
    f.ed.input("(");
    assert!(text(&f.ed).contains("()"));
    // Esc on a fresh blank line drops the auto indent
    run(&mut f.ed, &["normal_mode", "open_below", "normal_mode"]);
    assert!(text(&f.ed).contains("()\n\n}"), "{:?}", text(&f.ed));
    run(&mut f.ed, &["goto_file_start", "extend_line_below", "toggle_comments"]);
    assert!(text(&f.ed).starts_with("// fn main() {"), "{:?}", text(&f.ed));
}

// ---- protocol layer ----

fn test_shared(root: &Path) -> Arc<Shared> {
    let cfg = hxgo_common::Config {
        root: root.to_path_buf(),
        runtime: runtime(),
        web: PathBuf::new(),
        dev: true,
        opencode_port: 0,
    };
    shared(Ctx::new(cfg))
}

#[test]
fn seq_dedupe_per_client() {
    let f = fixture("a.txt", "x\n");
    let sh = test_shared(&f.root);
    let mut c = String::new();
    let hello = handle(&sh, &mut c, r#"{"t":"hello","rows":10,"cols":30,"client":"phone-1","last_seq":0}"#).unwrap();
    let v: Value = serde_json::from_str(&hello).unwrap();
    assert_eq!(v["t"], "frame");
    assert_eq!(c, "phone-1");
    handle(&sh, &mut c, r#"{"t":"open","path":"proj/a.txt"}"#);
    handle(&sh, &mut c, r#"{"t":"cmd","name":"insert_mode"}"#);
    handle(&sh, &mut c, r#"{"t":"input","seq":1,"text":"a"}"#);
    handle(&sh, &mut c, r#"{"t":"input","seq":2,"text":"b"}"#);
    // reconnect + replay of the unacked queue: 2 is a dup, 3 is new
    let mut c2 = String::new();
    let hello = handle(&sh, &mut c2, r#"{"t":"hello","rows":10,"cols":30,"client":"phone-1","last_seq":2}"#).unwrap();
    let v: Value = serde_json::from_str(&hello).unwrap();
    assert_eq!(v["ack"], 2);
    handle(&sh, &mut c2, r#"{"t":"input","seq":2,"text":"b"}"#);
    handle(&sh, &mut c2, r#"{"t":"input","seq":3,"text":"c"}"#);
    assert_eq!(sh.ed.lock().doc().text.to_string(), "abcx\n");
    let b = handle(&sh, &mut c2, r#"{"t":"buffers"}"#).unwrap();
    assert!(b.contains("\"proj/a.txt\""), "{b}");
    handle(&sh, &mut c2, r#"{"t":"command","line":"w proj/.git/config"}"#);
    assert!(sh.ed.lock().msg.as_ref().unwrap().1.contains("refusing"));
    let e = handle(&sh, &mut c2, r#"{"t":"nope"}"#).unwrap();
    assert!(e.contains("bad message"));
}

// ---- session persistence ----

#[test]
fn session_round_trip_keeps_everything() {
    let mut f = fixture("a.txt", "one\ntwo\nthree\n");
    std::fs::write(f.root.join("proj/b.rs"), "fn b() {}\n").unwrap();
    // a: unsaved edit, cursor on line 2, word selected
    run(&mut f.ed, &["insert_mode"]);
    f.ed.input("NEW ");
    run(&mut f.ed, &["normal_mode", "move_line_down", "move_next_word_start"]);
    let sel_a = sel_text(&f.ed);
    // b: clean, opened second; scratch with text third
    f.ed.open(&f.root.join("proj/b.rs"), Some(0)).unwrap();
    let root = f.root.clone();
    f.ed.command("new", &|p, _| Ok(root.join(p)));
    f.ed.input("scratch notes");
    // back to a, in normal mode
    f.ed.command("bn", &|p, _| Ok(root.join(p)));
    assert_eq!(f.ed.doc().name(), "a.txt");
    run(&mut f.ed, &["search_selection"]);
    let json = session::Session::capture(&f.ed).to_json();
    session::save(&f.root, &json).unwrap();

    // "restart": fresh editor from disk
    let mut ed = Editor::new(lang::init(&runtime()), f.root.clone());
    ed.set_viewport(20, 40);
    let s = session::Session::load(&f.root).unwrap();
    let r = root.clone();
    let warnings = s.restore(&mut ed, &|p| Some(r.join(p)));
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(ed.docs.len(), 3);
    assert_eq!(ed.doc().name(), "a.txt");
    assert_eq!(text(&ed), "NEW one\ntwo\nthree\n");
    assert!(ed.doc().is_modified());
    assert_eq!(sel_text(&ed), sel_a);
    assert_eq!(ed.mode, Mode::Normal);
    assert_eq!(ed.docs[1].name(), "b.rs");
    assert!(!ed.docs[1].is_modified());
    assert_eq!(ed.docs[2].text.to_string(), "scratch notes\n");
    // the file on disk is untouched; undo goes back to it
    assert_eq!(std::fs::read_to_string(f.root.join("proj/a.txt")).unwrap(), "one\ntwo\nthree\n");
    run(&mut ed, &["undo"]);
    assert_eq!(text(&ed), "one\ntwo\nthree\n");
    assert!(!ed.doc().is_modified());
    // registers survive: n searches for the selection captured before the restart
    run(&mut ed, &["search_next"]);
    // identical state gives identical JSON (so the writer can skip it)
    let s2 = session::Session::capture(&ed).to_json();
    assert_eq!(s2, session::Session::capture(&ed).to_json());
}

#[test]
fn session_skips_missing_files() {
    let f = fixture("a.txt", "x\n");
    std::fs::write(f.root.join("proj/gone.txt"), "y\n").unwrap();
    let mut ed = Editor::new(lang::init(&runtime()), f.root.clone());
    ed.open(&f.root.join("proj/gone.txt"), None).unwrap();
    ed.open(&f.root.join("proj/a.txt"), None).unwrap();
    session::save(&f.root, &session::Session::capture(&ed).to_json()).unwrap();
    std::fs::remove_file(f.root.join("proj/gone.txt")).unwrap();
    let mut ed2 = Editor::new(lang::init(&runtime()), f.root.clone());
    let r = f.root.clone();
    let w = session::Session::load(&f.root).unwrap().restore(&mut ed2, &|p| Some(r.join(p)));
    assert_eq!(w.len(), 1);
    assert_eq!(ed2.docs.len(), 1);
    assert_eq!(ed2.doc().name(), "a.txt");
}

#[test]
fn burst_replay_after_blip_and_restart_is_exactly_once() {
    let f = fixture("a.txt", "\n");
    let sh = test_shared(&f.root);
    let mut c = String::new();
    handle(&sh, &mut c, r#"{"t":"hello","rows":10,"cols":30,"client":"p","last_seq":0}"#);
    handle(&sh, &mut c, r#"{"t":"open","path":"proj/a.txt"}"#);
    handle(&sh, &mut c, r#"{"t":"cmd","name":"insert_mode"}"#);
    for i in 1..=3 {
        handle(&sh, &mut c, &format!(r#"{{"t":"input","seq":{i},"text":"{i}"}}"#));
    }
    // network blip: the offline queue replays 1..=6 on a new socket, some twice
    let mut c2 = String::new();
    handle(&sh, &mut c2, r#"{"t":"hello","rows":10,"cols":30,"client":"p","last_seq":3}"#);
    for i in [1, 2, 3, 4, 5, 5, 6, 4] {
        handle(&sh, &mut c2, &format!(r#"{{"t":"input","seq":{i},"text":"{i}"}}"#));
    }
    handle(&sh, &mut c2, r#"{"t":"key","seq":7,"key":"Backspace"}"#);
    handle(&sh, &mut c2, r#"{"t":"key","seq":7,"key":"Backspace"}"#);
    assert_eq!(sh.ed.lock().doc().text.to_string(), "12345\n");
    // persist, "restart", replay everything again: nothing doubles
    persist(&sh);
    drop(sh);
    let sh2 = test_shared(&f.root);
    let mut c3 = String::new();
    let hello = handle(&sh2, &mut c3, r#"{"t":"hello","rows":10,"cols":30,"client":"p","last_seq":7}"#).unwrap();
    let v: Value = serde_json::from_str(&hello).unwrap();
    assert_eq!(v["ack"], 7);
    assert_eq!(v["mode"], "insert");
    for i in 5..=8 {
        handle(&sh2, &mut c3, &format!(r#"{{"t":"input","seq":{i},"text":"{i}"}}"#));
    }
    assert_eq!(sh2.ed.lock().doc().text.to_string(), "123458\n");
    // quick switcher
    let b: Value = serde_json::from_str(&handle(&sh2, &mut c3, r#"{"t":"buffers"}"#).unwrap()).unwrap();
    assert_eq!(b["items"][0]["path"], "proj/a.txt");
    assert_eq!(b["items"][0]["project"], "proj");
    let id = b["items"][0]["id"].as_u64().unwrap();
    handle(&sh2, &mut c3, r#"{"t":"command","line":"new"}"#);
    handle(&sh2, &mut c3, &format!(r#"{{"t":"switch","id":{id}}}"#));
    assert_eq!(sh2.ed.lock().doc().name(), "a.txt");
}

#[test]
fn search_count_and_replace() {
    let mut f = fixture("a.txt", "foo bar foo baz foo\n");
    assert!(f.ed.search_status().is_null());
    f.ed.search("foo", false).unwrap();
    let s = f.ed.search_status();
    assert_eq!((s["index"].as_u64(), s["total"].as_u64()), (Some(2), Some(3)));
    // one: replaces the match under the selection, selects the next
    assert_eq!(f.ed.replace("foo", "qux", false).unwrap(), 1);
    assert_eq!(text(&f.ed), "foo bar qux baz foo\n");
    assert_eq!(sel_text(&f.ed), "foo");
    assert_eq!(f.ed.doc().sel.primary().from(), 16);
    // all: one undo step
    assert_eq!(f.ed.replace("foo", "x", true).unwrap(), 2);
    assert_eq!(text(&f.ed), "x bar qux baz x\n");
    run(&mut f.ed, &["undo"]);
    assert_eq!(text(&f.ed), "foo bar qux baz foo\n");
    assert!(f.ed.replace("nope", "x", true).is_err());
    f.ed.search("", false).unwrap();
    assert!(f.ed.search_status().is_null());
}

#[test]
fn clipboard_text_pastes_through_the_register() {
    let mut f = fixture("a.txt", "one\n");
    f.ed.set_register("two ".into());
    run(&mut f.ed, &["paste_before"]);
    assert_eq!(f.ed.doc().text.to_string(), "two one\n");
    run(&mut f.ed, &["goto_line_start", "extend_line_below", "yank"]);
    assert_eq!(f.ed.registers().0.join("\n"), "two one\n");
}
