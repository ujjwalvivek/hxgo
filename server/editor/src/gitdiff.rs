//! Gutter diff marks vs git HEAD, using the `git` CLI for the base and imara-diff for lines.
use imara_diff::{Algorithm, Diff, InternedInput};
use std::path::Path;
use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineDiff {
    Add,
    Mod,
    /// Lines were deleted just above this line.
    Del,
}

impl LineDiff {
    pub fn as_str(self) -> &'static str {
        match self {
            LineDiff::Add => "add",
            LineDiff::Mod => "mod",
            LineDiff::Del => "del",
        }
    }
}

/// HEAD version of `path`, or None when it isn't tracked / not in a repo. A file that is in a
/// repo but untracked returns Some("") so every line shows as added.
pub fn head_text(path: &Path) -> Option<String> {
    let dir = path.parent()?;
    let name = path.file_name()?.to_string_lossy().into_owned();
    let run = |args: &[&str]| {
        let mut c = Command::new("git");
        c.args(args).current_dir(dir).env("GIT_TERMINAL_PROMPT", "0");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        c.output().ok()
    };
    let inside = run(&["rev-parse", "--is-inside-work-tree"])?;
    if !inside.status.success() {
        return None;
    }
    let out = run(&["show", &format!("HEAD:./{name}")])?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Some(String::new())
    }
}

/// Per-line marks for `lines` visible lines of `after`.
pub fn line_marks(before: &str, after: &str, lines: usize) -> Vec<Option<LineDiff>> {
    let norm = |s: &str| s.replace("\r\n", "\n");
    let (before, after) = (norm(before), norm(after));
    let input = InternedInput::new(before.as_str(), after.as_str());
    let mut diff = Diff::compute(Algorithm::Histogram, &input);
    diff.postprocess_lines(&input);
    let mut marks = vec![None; lines.max(1)];
    for h in diff.hunks() {
        let (a, b) = (h.after.start as usize, h.after.end as usize);
        if a == b {
            let at = a.min(marks.len() - 1);
            if marks[at].is_none() {
                marks[at] = Some(LineDiff::Del);
            }
        } else {
            let kind = if h.before.is_empty() { LineDiff::Add } else { LineDiff::Mod };
            for m in marks.iter_mut().take(b).skip(a) {
                *m = Some(kind);
            }
        }
    }
    marks
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn marks() {
        let m = line_marks("a\nb\nc\nd\n", "a\nB\nc\nx\nd\n", 5);
        assert_eq!(m, vec![None, Some(LineDiff::Mod), None, Some(LineDiff::Add), None]);
        let m = line_marks("a\nb\nc\n", "a\nc\n", 2);
        assert_eq!(m, vec![None, Some(LineDiff::Del)]);
    }
}
