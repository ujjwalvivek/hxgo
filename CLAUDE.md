# hxgo

helide-web's counterpart for the phone: a phone-only code editor built on helix-core from Vivek's Helix fork, **ujjwalvivek/helide-rs**. Source on marchy: `~/Projects/claude.proj/hxgo`.

hxgo is not helide ported to a phone. It is a separate editor that shares helix-core, so helide features only arrive here when someone adds them, and only those that make sense with two thumbs. When one does arrive, it works the way helide already decided, not the way an easy-mode app would (fonecode, in oc.proj, is the easy-mode take; useful as a catalogue, not as a guide). docs/ideas.md is the list of candidates.

## Where it runs

- datacenter, user service `hxgo`, `~/Homelab/hxgo`, over the same code folder as helide-web (`/mnt/datapool/4/sourcecode`).
- tailscale serve on :8446 (HTTPS, identity headers) and `http://hxgo.home` (a Caddy redirect).
- Deploy with `deploy/deploy.sh` from marchy. Vivek checks changes on the live deploy, as with helide-web; a restart drops whatever runs inside the terminals, so say so before restarting.
- Tests run their own server (tests/e2e, port 8799); never point them at the live one.

## Architecture

- **Server:** one Rust program (`server/`, a Cargo workspace).
  - Editing runs on `helix-core` from helide-rs, a git dependency pinned to a commit (currently 4b6f933; the grammar builder's `HELIDE_REV` must match). The server owns documents, selections, transactions, undo, tree-sitter, and text objects / `expand_selection`.
  - Terminals: fish in a pty via `portable-pty`, with OSC 133 marks for command blocks. The agent tab runs the real opencode or claude TUI. File watching: `notify`. Fuzzy search: `nucleo`. Git through the `git` CLI. Web and WebSocket: `axum`.
  - Auth comes from Tailscale identity headers; the server binds to loopback only.
- **Phone:** a **Svelte** PWA (Vite) that only draws. It sends commands such as `expand_selection` or `move_next_word_start` and gets viewport frames back: visible lines, highlight spans, selections, gutter (git diff bars, diagnostics), and the status line.
- **No contenteditable anywhere** (so iOS doesn't zoom or jump). Code is drawn as plain DOM. Typing goes through one hidden `<textarea>` fixed at the top with 16px font. Typed characters show up locally right away and sync to the server in the background.
- **xterm.js only for the terminal and the agent.**
- PROTOCOL.md is the source of truth for the wire protocol; docs/architecture.md summarises it.

## UX (decided)

- It opens to a blank editor and uses **taps first**; the only gestures are the buffer swipe and scrolling. It's used with both thumbs.
- **Normal mode:** a two-thumb pad.
  - Top row: Files / Term / Agent / :w save.
  - Left side moves: b k w / h j l / ⌥i shrink, x line, ⌥o grow / gg % ge.
  - Right side acts: c d y / p u U / / n : / space gd i.
  - The pad never focuses an input, so the keyboard stays down.
- **Insert mode:** a key row (Esc, Tab, ◀ ▶, brackets, ; ") above the native iOS keyboard.
- **Panels hide the pad:**
  - **Left panel (88% width):** Files and Git tabs, closed with ✕ or a tap on the dimmed editor.
  - **Terminal (full screen, from the bottom):** each command collapses into a block with ✓ or ✗; long output stays folded; tapping a `file:line` opens it.
  - **Agent (full screen, from the right):** the real opencode or claude TUI; the name in the header switches between them.
- **Theme:** paper (helide-web's colours) is the default; rose (the dark palette hxgo started with) can be switched on. Media come from media/build.py: helide's mark and an HXGO wordmark. Font: JetBrains Mono. Square corners everywhere.
- Small UX calls like these are Claude's to make on its own.

## History

Built 2026-12-04 for a Windows PC (pwsh over ConPTY, `run.ps1`), which no longer runs it. Moved to datacenter on 2026-12-11 (v0.3.0). The Windows scripts are gone; a few `cfg(windows)` branches remain in the server and cost nothing.
