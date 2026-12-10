# hxgo architecture

This is a summary. The source of truth is [`PROTOCOL.md`](../PROTOCOL.md).

## The idea

The server does all the work and the phone only draws. The server owns the editor state: open documents, selections, undo history, mode, scroll, terminals, and even which panel the phone had open. The phone sends small commands like `expand_selection` and gets back a snapshot of what's on screen. Because everything lives on the server, the phone can sleep, lose signal, reload or be replaced, and it picks up where it left off.

```mermaid
flowchart LR
  subgraph Phone["Phone: Svelte PWA"]
    UI[pad, key row, renderer]
    XT[xterm.js: terminal, agent]
    Q[(offline edit queue)]
  end
  TS["tailscale serve<br/>HTTPS + identity"]
  subgraph PC["datacenter: hxgo on 127.0.0.1:8787"]
    G[guards: identity, host, origin, one device]
    ED["hxgo-editor<br/>/ws/edit"]
    SV["hxgo-services<br/>/api, /ws/events, /ws/pty"]
    LSP[language servers]
    PTY[fish, and the opencode<br/>and claude TUIs]
    GIT[git CLI]
    FS[(sourcecode repos)]
    DATA[(~/.local/share/hxgo)]
  end
  UI --> TS --> G
  XT --> TS
  G --> ED & SV
  ED --> FS & LSP & DATA
  SV --> FS & GIT & PTY & DATA
```

## Server

One Rust executable, built from the Cargo workspace in `server/`. Each crate builds and tests on its own.

| Crate | Owns |
|---|---|
| `hxgo` (`server/src/main.rs`) | Config, the Tailscale identity check, the static web build, and mounting the routers and guards |
| `hxgo-common` | `Ctx`: the config, an in-process event bus, and path helpers that keep every path inside the projects root and out of `.git` |
| `hxgo-editor` | `/ws/edit`: `helix-core` documents and commands, tree-sitter highlighting, git gutter, language servers, frames, and the saved session |
| `hxgo-services` | Projects, files, fuzzy find, the quick switcher, repos and git, terminals and the agent, UI state, the file watcher, the request guard, and the one-device session |

Key libraries: `axum`, `helix-core` from the [helide-rs](https://github.com/ujjwalvivek/helide-rs) fork (pinned to a commit), `portable-pty` for the terminals, `notify`, `nucleo` for fuzzy search, and `imara-diff` for the gutter.

The subsystems talk over the event bus. For example, when the editor saves a file it publishes `Saved`, and the Git panel refreshes. The events are `FsChanged`, `Saved` and `GitChanged`.

## Phone

A Svelte 5 app built with Vite into `web/dist`, which the server serves.

- **No `contenteditable`.** Code is plain DOM, one row per line, drawn from the server's frame: highlight spans, selections, cursors, the diff gutter and diagnostics.
- **One hidden `<textarea>`** pinned at the top with a 16px font takes the keyboard. At 16px iOS doesn't zoom, and because the textarea is pinned the page doesn't jump. The editor, terminal and agent each take a turn as the keyboard's target.
- **The pad never takes focus**, so tapping it doesn't raise the keyboard.
- **`visualViewport`** sizes the app to the space above the keyboard, and the phone tells the server how many rows fit.
- **xterm.js** draws the terminal and the agent.
- **Phone-only gate:** the app mounts only on a touch screen whose short side is at most 540px. Anything else gets a notice and opens no sockets.
- **Haptics:** `navigator.vibrate` on Android. On iOS 18 and later, which has no vibration API, a hidden switch control is clicked to play the system tick.

## Protocols

### Editor: `/ws/edit`

JSON over a WebSocket.

- The phone sends `hello` with its size, its client id and the last edit number it sent. After that it sends `cmd` (a Helix command name), `input` and `key` for typing, `tap`, `scroll`, `search`, `command` (a `:` line), `open`, `switch`, `complete` and `resize`.
- The server answers every visible change with a **frame**, a full snapshot of the viewport rather than a diff. A frame holds the document, mode, visible lines with highlight classes, diff marks and diagnostics, every selection and cursor, and the status line, including the name of the selected syntax node.
- Columns are UTF-16 code units, as in JS strings. Lines are 0-based on the wire.
- `completion` and `hover` replies carry language-server results.

### Typing never waits

Every `input` and `key` carries a sequence number that keeps rising across reconnects and reloads.

1. The phone applies the edit to its own copy of the line straight away, then sends it.
2. Unacknowledged edits are kept in a queue in `localStorage`, so they survive the app being closed.
3. On reconnect, `hello` tells the server the last number sent, and the phone replays its queue.
4. The server remembers the last number applied **per client** and skips anything at or below it, so each edit lands exactly once, even across a server restart.
5. Each frame's `ack` says how far the server has got, and the phone drops those edits from its queue.

The status line shows a counter when edits have waited more than 1.2 seconds.

### Services: `/api` and `/ws/events`

HTTP JSON for:

- projects, the file tree with git markers, fuzzy find, and creating, renaming and deleting files (deletes go to `.hxgo-trash/`)
- `/api/repos`: every git repo under the root, with branch, ahead and behind counts and the number of changes, for the Git panel's picker
- git status, diff, stage, unstage, commit, push, fetch and pull
- `/api/switch`: fuzzy ranking for the quick switcher over buffers, repos, files and commands
- `/api/buffers` and `/api/shells`
- `/api/state`: a JSON object owned by the UI (open panel, chosen repo, expanded folders and so on), saved on the server

`/ws/events` pushes `fs_changed`, `git_changed` and `saved` so the panels stay fresh.

### Terminals and the agent: `/ws/pty`

Terminals live on the server, keyed by an id, and reconnecting replays the last 1 MB of output. The default kind runs fish (pwsh on Windows), which marks each prompt and command with OSC 133, including the command line; a small hxgo profile adds the current directory and a short prompt. The phone uses those marks to fold output into pass and fail blocks. `kind=opencode` (`id=agent`) and `kind=claude` (`id=claude`) run the real agent TUIs from the projects root. Output is sent as binary frames.

## Persistence

| What | Where | When |
|---|---|---|
| Open buffers, unsaved text, selections, scroll, mode, yank register, last search, each client's last edit number | `<data>\editor-session.json` | About once a second, when something changed |
| Live terminals with their folder and scrollback | `<data>\terminals\` | Every 2 seconds |
| UI state | `<data>\ui-state.json` | When the phone changes it |
| Unsent edits | the phone's `localStorage` | On every keystroke |

`<data>` is `HXGO_DATA`, on datacenter `~/.local/share/hxgo`. After a restart, buffers come back as they were, but undo history starts fresh, so `u` on a restored unsaved buffer goes back to the file on disk. Terminals respawn in the same folder with their old scrollback and a `--- hxgo restarted ---` line.

## Security

Four layers check every request:

1. **Loopback only.** The server binds to `127.0.0.1`. Only `tailscale serve` reaches it.
2. **Identity.** `tailscale serve` adds `Tailscale-User-Login`. hxgo refuses requests without it, and checks it against `HXGO_ALLOW` if that's set. Dev mode skips this, and so may never run on 8787.
3. **Host and Origin guard.** hxgo answers only to the server's `*.ts.net` name, `localhost`, `127.0.0.1` and `HXGO_HOSTS`, which blocks DNS rebinding. `/api` calls need `X-Hxgo: 1` and must be same-origin. WebSocket upgrades need a matching `Origin`. So no other web page in your browser can drive hxgo.
4. **One device at a time.** Each phone has a client id. A second device gets `busy` (close code 4409, or HTTP 409) until it takes over. The first device is then told `evicted` (4410). The server frees the slot 30 seconds after its last socket closes. Requests with no client id, such as scripts and tests, aren't limited.

Paths are checked on the server too: nothing outside the projects root can be read or written, and writes into `.git` are refused.

## Design rules

There are two themes. **paper** is the default, the same colours as helide-web, so hxgo and the iPad look like one product. **rose** is the dark palette hxgo started with. Switch with "toggle theme" in the quick switcher; the choice is saved on the server with the rest of the UI state. The tokens are in `web/src/app.css` (paper under `:root`, rose under `:root[data-theme=rose]`), the terminal palettes in `web/src/lib/theme.js`, and the icons, wordmark and launch screens come from [`media/build.py`](../media/).

- **Square.** Every corner is square, enforced globally. No shadows and no gradients.
- **One accent.** The accent (paper `#9a3b26`, rose `#D392A7`) marks what you can act on: the right-hand keys, the active tab, and a save button with unsaved changes.
- **Mode colour stays in the mode block.** `NOR` is the accent, `INS` green and `SEL` amber. Only the block in the status line changes colour.
- **Semantic colours mean one thing.** Green means added or passed, red means removed or failed, and amber means pending or a warning.
- **Flat keys.** Keys are flat slabs on the night background, and 2px gaps draw the grid. Each keycap shows the key at top left and what it does at bottom right.
- **One font.** JetBrains Mono Nerd Font, with ligatures off.
- **No emoji.** Icons are a small SVG set drawn on the same grid.
- **Taps first.** The only gestures are the buffer swipe and the agent scroll, and nothing depends on a long press.

| Token | paper | rose | Use |
|---|---|---|---|
| night | `#ece5d7` | `#1D0912` | pad, key row and terminal background |
| bg | `#f8f1e3` | `#2A0E1A` | editor background, splash |
| surface | `#fcf8f0` | `#391423` | left-hand keys |
| panel | `#e6dfd2` | `#471B2C` | right-hand keys, current line |
| border | `#c1b7a9` | `#582337` | dividers |
| muted | `#6f665a` | `#BE728C` | labels |
| accent | `#9a3b26` | `#D392A7` | interactive emphasis, normal mode |
| fg | `#2b2620` | `#F1D1D9` | text |
| add | `#3f7a2a` | `#9CC4A8` | added, passed, insert mode |
| warn | `#8a6200` | `#E6B47A` | pending, warnings |
| err | `#b3261e` | `#F2879F` | errors |
