# hxgo

Phone-only code server built on the Helix fork **ujjwalvivek/helide-rs**: helide-web's counterpart for the phone. Project folder: `~/Projects/claude.proj/hxgo` on marchy.

**Now (2026-12-11):** it runs on datacenter as the user service `hxgo`, on tailscale serve :8446 and `http://hxgo.home`, over the same code folder as helide-web (`/mnt/datapool/4/sourcecode`). Terminals are fish; the agent tab runs opencode or claude. Theme paper (helide-web's), rose kept as a second theme. Deploy with `deploy/deploy.sh` from marchy; see docs/setup.md. Vivek checks changes on the live deploy, as with helide-web.

The rest of this file is the original Windows brief, kept for its design decisions; where it says Windows, pwsh or ConPTY, read datacenter, fish and a Linux pty.

## Goal
A **phone-only** code server that doesn't suck. It's a PWA reached over Tailscale. This Windows box is isolated: only Tailscale runs here, there's no existing code, and projects get built from scratch, often with opencode on free models. The iPad and PCs are already covered (Helix fork over ttyd or SSH), so don't optimise for them.

Design mockup (6 screens): https://claude.ai/artifact/X4E4amv3ZHUtw9zroS6kY1

## Architecture
- **Server:** one Rust exe on Windows.
  - Editing runs on `helix-core` from the user's Helix fork, github.com/ujjwalvivek/helide-rs (git dependency pinned to a commit; currently 607c23d). The server owns documents, selections, transactions, undo, tree-sitter, and text objects / `expand_selection`.
  - Shells: pwsh over ConPTY via `portable-pty`. File watching: `notify`. Fuzzy search: `nucleo`.
  - Git through the `git` CLI. opencode runs as `opencode serve`, proxied.
  - Web and WebSocket: `axum`.
  - Exposed with `tailscale serve` for HTTPS, which the PWA needs. Auth comes from Tailscale identity headers.
- **Phone:** a **Svelte** PWA (Vite) that only draws. It sends commands such as `expand_selection` or `move_next_word_start` and gets viewport frames back: visible lines, highlight spans, selections, gutter (git diff bars, diagnostics), and the status line.
- **No contenteditable anywhere** (so iOS doesn't zoom or jump). Code is drawn as plain DOM. Typing goes through one hidden `<textarea>` fixed at the top with 16px font. Typed characters show up locally right away and sync to the server in the background.
- **xterm.js only for the terminal.**

## UX (decided)
- It opens to a blank editor and uses **taps only, no gestures**. It's used with both thumbs.
- **Normal mode:** a two-thumb pad.
  - Top row: Files / Term / Agent / :w save.
  - Left side moves: b k w / h j l / ⌥i shrink, x line, ⌥o grow / gg % ge.
  - Right side acts: c d y / p u U / / n : / space gd i.
  - The pad never focuses an input, so the keyboard stays down.
- **Insert mode:** a key row (Esc, Tab, ◀ ▶, brackets, ; ") above the native iOS keyboard.
- **Panels hide the pad:**
  - **Left panel (88% width):** Files and Git tabs, closed with ✕ or a tap on the dimmed editor.
    - Files: fuzzy search plus a project tree with git markers. The search box brings up the keyboard and shrinks the list. There's a "+ New project" button.
    - Git: branch with ahead/behind counts, Fetch, changed files with +/− counts and a stage toggle, commit message, Commit, Push, recent commits.
  - **Terminal (full screen, from the bottom):** each command collapses into a block with ✓ or ✗; long output stays folded; tapping an error line opens the file. Below that are command chips and the prompt, then an Esc/Ctrl/Tab/↑/↓/|/~ row and the native keyboard. Command blocks come from pwsh OSC 133 prompt marks.
  - **Agent (full screen, from the right):** a thin opencode client, with the prompt above the native keyboard.
- **Theme:** paper (helide-web's colours) is the default; rose (the dark palette hxgo started with) can be switched on. Media come from media/build.py. Font: JetBrains Mono.
- Small UX calls like these are Claude's to make on its own.

## Phases
1. **Risk spike:** iOS keyboard and `visualViewport`, input over the tailnet round trip, pwsh over ConPTY.
2. **Editor:** wrap helix-core, define the viewport protocol, build the renderer, pad and insert mode.
3. **Panels:** Files and search, Git, Terminal blocks, Agent.
4. **Polish:** reconnect after the phone sleeps, multiple shells, LSP later.

Deliverable: a working build here, `run.ps1` that builds and starts the server, and `tailscale serve` set up so the phone reaches it over HTTPS.

Run phase 1's risk spike first and report what you find before building the rest.

## Notes
- The user's other editor, mibi (github.com/ujjwalvivek/mibi, Zig, compiles to wasm), is the fallback only. We're not using it.
- Ask before installing tools (Rust, Node, Git, opencode) on this PC.
