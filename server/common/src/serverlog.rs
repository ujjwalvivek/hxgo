//! The server's own log, kept in memory too: the last lines, which `:log-open` shows in a buffer
//! (when a language server or an agent won't start, this is where it says why).
use std::sync::Mutex;
use std::collections::VecDeque;
use std::io::Write;

const KEEP: usize = 400;

static LINES: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

/// A writer for tracing: each record goes to stderr as before, and into the ring without colours.
pub struct Tee;

impl Write for Tee {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        std::io::stderr().write_all(buf)?;
        let text = String::from_utf8_lossy(buf);
        let mut lines = LINES.lock().unwrap();
        for l in text.lines().filter(|l| !l.trim().is_empty()) {
            if lines.len() == KEEP {
                lines.pop_front();
            }
            lines.push_back(strip_ansi(l));
        }
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        std::io::stderr().flush()
    }
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\x1b' && it.peek() == Some(&'[') {
            it.next();
            for d in it.by_ref() {
                if d.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// The kept lines, oldest first.
pub fn lines() -> Vec<String> {
    LINES.lock().unwrap().iter().cloned().collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn strips_colours() {
        assert_eq!(super::strip_ansi("\x1b[2m2026\x1b[0m \x1b[32m INFO\x1b[0m hi"), "2026  INFO hi");
    }
}
