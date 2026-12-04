# hxgo

hxgo is a phone-first code editor in the spirit of Helix. A single Rust program runs on your Windows PC and does all the real editing work with `helix-core`. Your phone opens it as a web app (PWA) over Tailscale and only draws the screen and sends taps. You edit with two thumbs on an on-screen pad, with no gestures and no `contenteditable`, so iOS never zooms or jumps around.

> **Status (4 Dec 2026):** hxgo is mid-build. The wire protocol, server skeleton, `run.ps1` and a UI prototype exist. The editor engine, file and git services, terminal blocks and the agent panel are still being written. These docs describe the design as specified in `PROTOCOL.md` and `CLAUDE.md`. Anything marked *(planned)* isn't working yet.

## What you get

- **Editor:** Helix motions, selections, text objects, `expand_selection` / `shrink_selection` on the syntax tree, undo/redo, tree-sitter highlighting, and git diff bars in the gutter.
- **Two-thumb pad:** movement keys on the left, actions on the right. Tapping the pad never raises the keyboard.
- **Insert mode:** the iOS keyboard plus a row of coding keys (Esc, Tab, arrows, brackets, `;`, `"`). Typing shows up instantly and syncs to the PC in the background.
- **Files and Git panel:** fuzzy file search, a project tree with git markers, new projects, and staging, commit, push and fetch.
- **Terminal:** persistent PowerShell 7 shells on the PC. Each command folds into a block marked ✓ or ✗.
- **Agent:** a thin client for `opencode serve` running on the PC.
- **Theme:** pastel rose with JetBrains Mono.

## Quick start

On the PC, in PowerShell 7:

```powershell
cd C:\Users\Vivi\.devlogs\hxgo
./run.ps1
```

The script builds everything, points `tailscale serve` at the server and prints `Phone URL: https://<your-pc>.<tailnet>.ts.net`. Open that URL in Safari on the phone, then use **Share → Add to Home Screen**.

See [setup.md](setup.md) for the full walkthrough.

## Docs

| Doc | What's in it |
|---|---|
| [setup.md](setup.md) | Prerequisites, building, running, Tailscale, adding to the home screen, configuration, troubleshooting |
| [keymap.md](keymap.md) | Cheat sheet for the pad, the insert row, the terminal keys and `:` commands |
| [architecture.md](architecture.md) | How the server and the phone fit together, summarised from `PROTOCOL.md` |
| [`../PROTOCOL.md`](../PROTOCOL.md) | The wire protocol itself, which is the source of truth |
| [hxgo-assets/](hxgo-assets/) | Icons, splash screens, manifest and theme |

## Not goals

- iPad and desktop. Those already have the Helix fork over ttyd or SSH.
- Gestures. Everything is a tap.
- Running anywhere but the PC. The phone is only a screen.
