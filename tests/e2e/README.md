# hxgo end-to-end tests

Playwright suite for hxgo, in two parts:

- **protocol/**: talks to the server directly (WebSocket + HTTP) and checks it against `PROTOCOL.md`:
  `/ws/edit` (frames, every `cmd` name, `:` commands, UTF-16 columns, highlight classes, git diff gutter,
  disk reloads, acks), `/api` files/find/tree/git, `/ws/events`, `/ws/pty` with OSC 133 marks,
  static serving and the Tailscale identity gate, and (opt-in) the opencode agent pty (`/ws/pty?kind=opencode`).
- **ui/**: the PWA in WebKit at iPhone SE (3rd gen), iPhone 15 and iPhone 15 Pro Max sizes with touch:
  layout rules, pad keys, tapping in code, insert mode, optimistic typing on a slow link, reconnects,
  Files/Git/Terminal/Agent panels.

## Run

```
cd tests/e2e
npm ci
npx playwright install webkit            # or use Helium, below
npx playwright test                      # everything
npx playwright test --project=protocol   # server only, no browser
npx playwright test --project=iphone-15  # one phone size
npx playwright show-report
```

Global setup builds fixture projects (`alpha` git+dirty, `beta` plain, `gamma` git+clean, with bare remotes)
in a temp folder, then starts `server/target/release/hxgo` (or `debug`, or `HXGO_BIN`) with `HXGO_DEV=1` on port 8799
(8787 refuses dev mode), `HXGO_WEB=web/dist`, `HXGO_RUNTIME=server/runtime`. Build first: `npm run build` in `web/`,
`cargo build --release -p hxgo` in `server/`, and the grammars (`deploy/deploy.sh` builds them, or
`cargo run --release -p hxgo-editor --bin hxgo-grammars -- server/runtime`). It never touches the live hxgo on datacenter.

On marchy Playwright's WebKit isn't installed; run the phone projects in Helium with
`HXGO_E2E_BROWSER=chromium HXGO_E2E_BROWSER_PATH=/opt/helium-browser-bin/helium`.
Server output goes to `tests/e2e/.state/server.log`.

| env | meaning |
|---|---|
| `HXGO_BIN` | binary to start instead of the default |
| `HXGO_E2E_PORT` | port for the suite's server (default 8799; the auth tests also use 8798 and 8797) |
| `HXGO_E2E_URL` + `HXGO_E2E_ROOT` | use a server you already started; fixtures are rebuilt inside its root (alpha/beta/gamma are wiped) |
| `HXGO_E2E_KEEP=1` | keep the temp fixture folder after the run |
| `HXGO_E2E_BROWSER=chromium` | run the phone projects in Chromium instead of WebKit (stand-in where WebKit can't be installed) |
| `HXGO_E2E_BROWSER_PATH` | browser executable to launch |
| `HXGO_E2E_LSP=1` | also wait for a real rust-analyzer diagnostic (needs rust-analyzer) |
| `HXGO_E2E_AGENT=1` | also test the opencode agent pty (starts opencode) |

Each UI test resets UI state with `PUT /api/state {}` and takes over the single-device slot if a previous page still holds it.
The suite's server gets its own temp `HXGO_DATA`, so your saved terminals and UI state are never touched.

The editor is process-global, so everything runs in one worker, in order. Each editor test opens its own
scratch file under `beta/t/`. Git commits only happen in `gamma`; `alpha`'s working tree is left as the fixture made it,
because the diff-gutter tests depend on it.

Clients follow the server's request guard: `X-Hxgo: 1` on every `/api` request and
`Origin: http://127.0.0.1:<port>` on WebSocket upgrades (`lib/env.ts` `H`, `wsOpts`). `/ws/pty` output is binary frames,
decoded as streaming UTF-8.

Terminal tests run against whichever shell hxgo starts: fish on Linux, pwsh on Windows. Each terminal spec keeps a
small table of the commands per shell; the marks they check are the same (fish puts the command line in `133;C`,
pwsh sends `633;E`; `lib/pty.ts` `cmdline()` reads either).

## UI selector contract (`data-testid`)

All selectors live in `lib/sel.ts`; rename there if the app uses different names.

| testid | where | attributes |
|---|---|---|
| `editor` | code area | |
| `line` | one doc line | `data-n` = 0-based doc line |
| `line-text` | the text part of a line (no gutter) | |
| `gutter-diff` | git bar inside a line | `data-kind` = add / mod / del |
| `cursor`, `sel` | cursor block/bar, selection spans | `data-primary` on the primary cursor |
| `status-mode` `status-pos` `status-sel` `status-msg` | status line | mode text contains NOR / INS |
| `doc-name`, `doc-modified` | top bar | `doc-modified` only rendered when modified |
| `conn` | connection indicator (can be invisible) | `data-state` = open / closed |
| `input` | the hidden textarea | |
| `pad` | normal-mode pad | every key is a button with `data-cmd` = helix command name, or `files` `term` `agent` `save` `search` `command` `space` |
| `keyrow` | insert-mode key row | buttons with `data-key` = `Esc` `Tab` `Left` `Right` `(` `[` `{` `;` `"` |
| `cmdline`, `searchline` | `:` and `/` inputs | |
| `panel-files`, `tab-files`, `tab-git`, `panel-close`, `scrim` | left panel | |
| `file-search`, `find-result`, `tree-item` | Files tab | `data-path` (wire path); `tree-item` also `data-git` (M/A/D/C, absent when clean) and `data-dir` |
| `new-project`, `new-project-name`, `new-project-create` | Files tab | |
| `git-branch`, `git-ahead`, `git-behind`, `git-fetch` | Git tab header | |
| `git-file` | changed file row | `data-path` (project-relative, as `/api/git` gives it) |
| `stage-toggle` | inside `git-file` | `aria-pressed` = true / false |
| `commit-msg`, `commit`, `push`, `git-log-item` | Git tab | |
| `git-repo`, `git-repo-item` | Git repo picker | |
| `switcher`, `switch-q`, `switch-item` | quick switcher (space) | `switch-item` has `data-kind` = buffer / file / repo / command |
| `lsp`, `lsp-detail` | LSP state segment in the status line and its popover | `lsp` has `data-state` |
| `pending` | status line | shown while edits wait > 1.2 s for an ack |
| `elsewhere`, `take-over` | connected-elsewhere wall | `data-state` = busy / evicted |
| `phone-only` | gate for non-touch / large screens (`?anysize` bypasses) | |
| `panel-term`, `term-block`, `term-input`, `term-run`, `term-chip`, `term-close`, `term-ref` | Terminal | `term-block` has `data-status` = ok / err / running; `term-ref` is a tappable file:line link; `term-input` is a button that focuses `input` |
| `agent-tap`, `term-tap` | tap layers over the agent screen and raw terminal | taps must leave focus on `input` |
| `panel-agent`, `agent-screen`, `agent-close`, `agent-zoom-in`, `agent-zoom-out`, `agent-restart` | Agent (opencode TUI in xterm over `/ws/pty?id=agent&kind=opencode`) | |

Pad `data-cmd` values: b `move_prev_word_start`, k `move_line_up`, w `move_next_word_start`, h `move_char_left`,
j `move_line_down`, l `move_char_right`, ⌥i `shrink_selection`, x `extend_line_below`, ⌥o `expand_selection`,
gg `goto_file_start`, % `select_all`, ge `goto_last_line`, c `change_selection`, d `delete_selection`, y `yank`,
p `paste_after`, u `undo`, U `redo`, / `search`, n `search_next`, : `command`, space `space`, gd `goto_definition`, i `insert_mode`.

## Choices the tests make where PROTOCOL.md is silent

These are assertions, not facts from the spec. If the server does something else on purpose, change the test.

- Messages on one socket are handled in order, so `{"t":"buffers"}` works as a barrier (`lib/edit.ts` `sync()`).
- `open` of a path outside the root replies with an `error` msg and keeps the current buffer.
- Event paths (`fs_changed`, `saved`) are wire paths (`project/rel`), not absolute paths.
- `:new` gives `doc.path: null`; `:w` on it is an `error` msg.
- `.hxgo-trash/` is hidden from tree and find.
- Unknown `/api/*` routes are 404 JSON, not the SPA fallback.
- `/api/shells/kill` closes the socket of that shell.
