# hxgo architecture

This is a summary. The source of truth is [`PROTOCOL.md`](../PROTOCOL.md).

## The big idea

The PC does all the thinking and the phone only draws. The server owns every bit of editor state: open documents, selections, undo history, mode and scroll position. The phone sends small commands like `expand_selection` and gets back a snapshot of what's on screen. Because the state lives on the PC, the phone can sleep, lose signal or reload, and it picks up where it left off.

```mermaid
flowchart LR
  subgraph Phone["Phone (PWA, Svelte)"]
    UI[Pad, insert row, renderer]
    XT[xterm.js terminal]
  end
  subgraph Tailnet
    TS["tailscale serve<br/>HTTPS + identity headers"]
  end
  subgraph PC["Windows PC: hxgo.exe on 127.0.0.1:8787"]
    AUTH[auth check]
    ED["hxgo-editor<br/>/ws/edit"]
    SV["hxgo-services<br/>/api/*, /ws/events, /ws/pty, /agent/*"]
    WEB[static web/dist]
    PTY[pwsh via ConPTY]
    GIT[git CLI]
    OC[opencode serve]
    FS[(projects folder)]
  end
  UI -- WebSocket + HTTPS --> TS --> AUTH
  XT --> TS
  AUTH --> ED & SV & WEB
  ED --> FS
  SV --> FS & GIT & PTY & OC
```

## Server

One Rust executable, built from a Cargo workspace in `server/`. Each crate builds and tests on its own.

| Crate | Owns |
|---|---|
| `hxgo` (`server/src/main.rs`) | Config from env vars, the Tailscale auth check, serving the web build, mounting the routers |
| `hxgo-common` | `Ctx`: the config plus an in-process event bus, and path helpers that keep every path inside the projects root |
| `hxgo-editor` | `/ws/edit`: documents, commands, tree-sitter highlighting and viewport frames, built on `helix-core` |
| `hxgo-services` | Files, fuzzy search, projects, git, terminals, the opencode proxy and the file watcher |

Key libraries: `axum` for HTTP and WebSockets, `helix-core` from the [helide-rs](https://github.com/ujjwalvivek/helide-rs) fork (pinned to a commit), `portable-pty` for ConPTY, `notify` for file watching, `nucleo` for fuzzy search, and `imara-diff` for gutter diff bars.

The subsystems talk through the event bus in `hxgo-common`. For example, when the editor saves a file it publishes `Saved`, and the git panel refreshes. The events are `FsChanged`, `Saved` and `GitChanged`.

### Auth

The server listens only on loopback. `tailscale serve` terminates HTTPS (which a PWA needs) and adds `Tailscale-User-Login` to each request. Every route checks for that header, optionally against an `HXGO_ALLOW` list. `HXGO_DEV=1` skips the check for local development.

## Phone

A Svelte 5 app built with Vite into `web/dist`, which the server serves.

- **No `contenteditable`.** Code is plain DOM, one row per line, with highlight spans, selection ranges, cursors and a gutter, all drawn from the server's frame.
- **One hidden `<textarea>`** pinned at the top with a 16px font catches typing. 16px stops iOS from zooming, and pinning it stops the page from jumping when the keyboard opens.
- **The pad never takes focus**, so tapping it doesn't bring up the keyboard.
- **`visualViewport`** sizes the app to the space above the keyboard, and the client tells the server how many rows fit.
- **xterm.js** is used only for the terminal.

## Protocols

### Editor: `/ws/edit`

JSON over a WebSocket.

- The client sends `hello` with its size, then `cmd` (a Helix command name), `input` and `key` for typing, `tap`, `scroll`, `search`, `command` (a `:` line), `open` and `resize`.
- The server answers every visible change with a **frame**: a full snapshot of the viewport, not a diff. It holds the document info, mode, the visible lines (plus 8 extra for wrapping) with highlight classes, git diff markers and diagnostics, every selection and cursor, and the status line, including the name of the selected syntax node ("macro call", "closure").
- Columns are UTF-16 code units, the same as JS string indices. Lines are 0-based on the wire.

**Typing feels instant** thanks to optimistic echo. Each `input` carries a sequence number. The client splices the text into its own copy of the line straight away, then replaces its state wholesale once a frame arrives whose `ack` is at least that number. Over the tailnet the round trip is hidden.

### Services: `/api/*` and `/ws/events`

Plain HTTP JSON for projects, the file tree (with git markers), fuzzy find, file create, rename and delete (to `.hxgo-trash/`), and git status, stage, commit, push, fetch, pull and diff. `/ws/events` pushes `fs_changed`, `git_changed` and `saved` so the panels stay fresh.

### Terminals: `/ws/pty`

Shells are persistent on the PC and keyed by an id, so reconnecting replays the last 256 KB of output. Each runs `pwsh` with a small hxgo profile that emits OSC 133 prompt marks (prompt start, command start, exit code) plus the command line and current directory. The client uses those marks to fold output into ✓ / ✗ command blocks.

### Agent: `/agent/*`

hxgo starts `opencode serve` on loopback the first time it's needed, restarts it if it dies, and proxies `/agent/*` to it verbatim, including the server-sent event stream. The phone speaks opencode's own HTTP API through that proxy and picks the project with `?directory=`.

## Paths

On the wire every path is `project/rel/path` with forward slashes, relative to the projects root (`HXGO_ROOT`). The server resolves and checks each one, so nothing outside the root can be read or written.

## Build phases

1. **Risk spike:** the iOS keyboard and `visualViewport`, typing latency over the tailnet, pwsh over ConPTY.
2. **Editor:** wrap `helix-core`, the viewport protocol, the renderer, pad and insert mode.
3. **Panels:** Files and search, Git, Terminal blocks, Agent.
4. **Polish:** reconnect after sleep, multiple shells, and LSP later.
