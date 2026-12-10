# hxgo wire protocol

Server: one Rust program on 127.0.0.1:8787 (datacenter), reached only via `tailscale serve` (HTTPS, port 8446).
Every route sits behind the Tailscale identity check in `server/src/main.rs` (skipped when `HXGO_DEV=1`).

Paths on the wire are **"project/rel/path" with forward slashes**, relative to the projects root
(`HXGO_ROOT`; on datacenter `/mnt/datapool/4/sourcecode`, helide-web's code folder; default `~/.devlogs`; each sub-folder is a project).
Use `Ctx::safe_path` / `Ctx::rel` (hxgo-common) to convert.
Text columns on the wire are **UTF-16 code units** (what JS string indices are). Lines are **0-based** on the wire;
the UI shows them 1-based.

Workspace layout (each crate builds and tests on its own):

| crate | dir | owns |
|---|---|---|
| `hxgo` (bin) | `server/src/main.rs` | config, auth, static files, mounting routers |
| `hxgo-common` | `server/common` | `Ctx` (config + event bus), path helpers |
| `hxgo-editor` | `server/editor` | `/ws/edit` — helix-core documents, commands, highlight, frames |
| `hxgo-services` | `server/services` | `/api/*` files, search, git, projects, repos; `/ws/pty` (the shell, and the opencode and claude TUIs); `/ws/events`; fs watcher |

Web: `web/` Svelte 5 + Vite. Build output `web/dist` is served by the exe.

---

## 0. One client at a time

Only one phone (client) may use hxgo at once. Enforced by the global guard in `server/src/main.rs`, so it covers every route.
- **Client id:** `?client=<id>` on every WebSocket, `X-Hxgo-Client: <id>` on every fetch (the same stable id `hello` sends).
  No client id means no limit (scripts, tests).
- **Busy:** a non-holder's WebSocket is accepted, sent `{"t":"busy","by":"<client>","since":<ms>}` and closed with code
  4409; HTTP answers 409 `{"code":"busy"}`.
- **Take over:** `?takeover=1` on a socket, `X-Hxgo-Takeover: 1` on a fetch, or `POST /api/session {"take":true}`.
  `GET /api/session` returns the current holder.
- **Evicted:** the old holder gets `{"t":"evicted","by":"<client>"}` and close 4410 on `/ws/events` and `/ws/pty`; the UI
  then closes its own `/ws/edit`.
- The holder is released 30 s after its last socket closes.

## 1. Editor — `GET /ws/edit` (WebSocket, JSON text frames)

The server owns all editor state (open buffers, selections, history, mode, scroll). State lives in a
process-global editor, **not** per connection, so a phone that sleeps and reconnects gets its session back.
The session also survives a server restart: about once a second (when something changed) the server writes open
buffers (full text of unsaved ones), selections, scroll, mode, active buffer, the yank register and last search to
`<data>/editor-session.json` (`<data>` = `HXGO_DATA`, on datacenter `~/.local/share/hxgo`), and restores it at startup,
together with each client's last applied seq, so a replay after a restart is still applied exactly once. Undo history is not kept; a restored unsaved
buffer shows modified and `u` goes back to the version on disk. Files that vanished are dropped with a `status.msg` warning.
Only one client is expected; if two connect, both get frames.

### Client → server

| msg | meaning |
|---|---|
| `{"t":"hello","rows":R,"cols":C,"client":"<uuid>","last_seq":N}` | first message after connect. `client` is a stable id (localStorage), `last_seq` the highest seq the client has sent. Server replies with a full frame of the current buffer (or a scratch buffer if none). `client`/`last_seq` are optional. |
| `{"t":"resize","rows":R,"cols":C}` | viewport changed (keyboard opened, rotation). `rows` = how many **doc lines** fit with no wrapping; `cols` = monospace columns for text after the gutter. |
| `{"t":"open","path":"proj/src/main.rs","line":L?}` | open (or switch to) a file; optional 0-based line to jump to. |
| `{"t":"cmd","name":"move_next_word_start","count":1}` | run a named command (table below). |
| `{"t":"input","seq":N,"text":"ab"}` | insert mode: insert text at every cursor. |
| `{"t":"key","seq":N,"key":"Backspace"}` | insert mode special key: `Backspace` `Delete` `Enter` `Tab` `Left` `Right` `Up` `Down` `Home` `End`. |
| `{"t":"tap","line":L,"col":C}` | put the cursor at that spot (collapses to one cursor). In insert mode stays in insert. |
| `{"t":"scroll","top":L}` | client wants this first visible line (used when wrapping pushed the cursor off screen). |
| `{"t":"search","pattern":"re","backwards":false}` | regex search from cursor, select the match; pattern is remembered for `search_next` (and `status.search`). Smart case (all lowercase = case-insensitive). Escape the pattern for a literal find. `"pattern":""` clears the search. |
| `{"t":"replace","pattern":"foo","with":"bar","all":false,"seq":N}` | **literal**, case-sensitive replace. `all:false`: the match under the primary selection (else the next one after it, wrapping), then selects the following match. `all:true`: every match in the buffer, one undo step. `seq` counts like `input`. Reply `msg` info "replaced N" (warn "no matches"). |
| `{"t":"command","line":"w"}` | typed `:` command (table below). |
| `{"t":"buffers"}` | ask for the buffer list (reply `buffers`). |
| `{"t":"preview"}` | ask for the current buffer rendered as Markdown (unsaved edits included); reply `{"t":"preview","id","rev","path","html"}` to this connection only. Raw HTML in the file comes back escaped. Relative links become `hxgo-file:<wire path>[#frag]` and relative images `hxgo-img:<wire path>`, resolved against the file's folder and never above its project. |
| `{"t":"register"}` | ask for the yank register (reply `{"t":"register","text":"…"}`, selections joined by newlines); the phone copies it to its clipboard after `y`. |
| `{"t":"set_register","text":"…"}` | fill the yank register from the phone's clipboard; `paste_after` / `paste_before` then paste it. |
| `{"t":"switch","id":N}` | switch to an open buffer by `doc.id` (quick switcher; works for scratch buffers). |
| `{"t":"complete"}` | ask the language server for completions at the primary cursor (reply `completion`). |
| `{"t":"complete_accept","index":I,"seq":N}` | insert item `I` of the last `completion` reply (replaces the typed prefix `from..to`). `seq` counts like `input`. |

`seq` is a per-client counter on `input`/`key` that keeps rising across reconnects (and page reloads: keep it in localStorage). The server remembers the last
seq applied **per client id**, silently skips any `input`/`key` with `seq <=` that, and every frame a connection
receives carries that client's value as `ack`. After `hello` the client replays its unacked queue. If the server has
no record of the client (it restarted), it adopts `last_seq` from hello so replays are not applied twice.

### Commands (`cmd.name`) — Helix names, helix-core semantics

Semantics follow Helix exactly (the server calls the same helix-core functions as helix-term):
`w`/`b`/`e` leave the word **selected**; `h j k l`, `gg`, `ge`, line start/end, page moves collapse to a 1-wide block.
In normal mode the cursor is the char under the block; in insert mode `cursors[].c` is where the next char goes (bar).
Typing (`input`) while in normal mode switches to insert first. A single typed bracket/quote is auto-paired.
`count` is optional (default 1).

Movement:
`move_char_left` `move_char_right` `move_line_up` `move_line_down`
`move_next_word_start` (w) `move_prev_word_start` (b) `move_next_word_end` (e)
`goto_file_start` (gg) `goto_last_line` (ge) `goto_line_start` `goto_line_end` `goto_first_nonwhitespace`
`page_up` `page_down` `half_page_up` `half_page_down`
also: `goto_file_end` `move_prev_word_end` `move_next_long_word_start` `move_prev_long_word_start` `move_next_long_word_end`
`extend_char_left` `extend_char_right` `extend_line_up` `extend_line_down` `extend_line_above`

Selection:
`select_all` (%) `extend_line_below` (x) `expand_selection` (⌥o) `shrink_selection` (⌥i)
`select_next_sibling` `select_prev_sibling` `collapse_selection` (;) `flip_selections` (⌥;) `keep_primary_selection` (,)
`match_brackets` (mm) `select_textobject_inner:<ch>` / `select_textobject_around:<ch>` where ch ∈ `w W p ( [ { < " ' \` f t a c` (mi / ma)

Edit:
`change_selection` (c → insert) `delete_selection` (d) `yank` (y) `paste_after` (p) `paste_before` (P)
`undo` (u) `redo` (U) `insert_mode` (i) `append_mode` (a) `insert_at_line_start` (I) `insert_at_line_end` (A)
`open_below` (o) `open_above` (O) `normal_mode` (Esc) `indent` (>) `unindent` (<) `toggle_comments` (ctrl-c)
`search_next` (n) `search_prev` (N) `search_selection` (*)
`goto_definition` (gd): jumps to the definition via the language server (opens the file if needed; multiple results → first one).
`hover`: reply `hover` with the language server's docs for the symbol under the cursor.
Both answer with a `msg` info when no server covers the file ("no language server installed for rust", "scratch buffer has no language server"…).

Unknown names → `{"t":"msg","level":"warn","text":"unknown command X"}`.

Registers: one default yank register on the server (yank / delete / change fill it). Phone clipboard is not touched.

### `:` commands (`command.line`)
`w` / `write` (save), `w!`, `wq` / `x`, `q` / `close` (close buffer; `q!` discards), `e <path>` / `open <path>`,
`<number>` (goto line, 1-based), `reload`, `new` (scratch), `buffers` / `ls`, `bn` / `bp` (next/prev buffer),
`log-open` (the server's last 400 log lines in a scratch buffer, like Helix's `:log-open`),
`unwrapmd` / `unwrap-md` (helide's: join hard-wrapped Markdown prose in the selections, or the whole buffer of a Markdown
file; one undo step),
`set …` is client-side, ignored. `w <path>` / `wq <path>` save to a new path (e.g. a scratch buffer). Paths go through
`Ctx::safe_path` (writes into `.git` are refused).
Errors come back as `msg` with level `error`.

### Server → client

**frame** — sent after every state change that's visible (and on hello/resize/scroll). Full snapshot of the viewport, no diffs.
```json
{"t":"frame","ack":12,
 "doc":{"id":3,"rev":57,"path":"notes-cli/src/main.rs","name":"main.rs","project":"notes-cli","modified":true,"lang":"rust","lines":128},
 "mode":"normal",
 "top":0,
 "lines":[
   {"n":0,"text":"use std::fs;","hl":[[0,3,"keyword"],[4,7,"namespace"]],"diff":null,"diag":null},
   {"n":3,"text":"    let path = \"notes.txt\";","hl":[...],"diff":"mod","diag":"warning"}
 ],
 "sels":[{"l":5,"from":19,"to":38}],
 "cursors":[{"l":5,"c":37,"primary":true}],
 "status":{"pos":"6:38","sel":"macro call","sels":1,"msg":"","diags":{"e":0,"w":1},
           "lsp":{"name":"rust-analyzer","state":"ready","detail":"","progress":null}},
 "diags":[{"l":3,"from":8,"to":12,"sev":"warning","msg":"`path` could be a &str const"}]}
```
- `doc.id` is stable per open buffer; `doc.rev` increases on every text change of that buffer (undo included), so the
  client can drop frames older than what it has. `doc.path`/`doc.project`/`doc.lang` are null for a scratch buffer.
  `doc.lines` counts visible lines (a trailing newline does not add an empty last line).
- `lines`: doc lines `top .. top+rows+8` (8 extra so client-side wrapping can fill the screen). `text` has no line ending; tabs expanded to 4 spaces **is not done** — client renders tabs with `tab-size:4`.
- `hl`: non-overlapping `[from,to,class]` in UTF-16 cols, sorted. `class` is one of
  `keyword` `string` `comment` `function` `type` `number` `constant` `variable` `builtin` `property`
  `punctuation` `operator` `attribute` `tag` `macro` `namespace` `label` `escape` `special` `error`
  (map Helix scopes by prefix: `keyword.*`→keyword, `string.*`→string, `function.macro`→macro, `function.*`→function,
  `type.*`/`constructor`→type, `constant.numeric.*`→number, `constant.character.escape`→escape, `constant.builtin.*`→builtin,
  `constant.*`→constant, `variable.builtin`→builtin, `variable.other.member`→property, `variable.parameter`→variable,
  `comment.*`→comment, `punctuation.*`→punctuation, `operator`→operator, `attribute`→attribute, `tag`→tag,
  `namespace`→namespace, `label`→label, `special`→special; others dropped).
- `diff`: `add` | `mod` | `del` (deleted lines above this one) vs git `HEAD`, or null. Recomputed (debounced) on edit/save.
- `diag`: worst severity on that line (`error` | `warning` | `info` | `hint`) or null.
- `diags`: diagnostics that start on a `lines` row, `{l, from, to, sev, msg}` (UTF-16 cols on line `l`; `to` is on the
  same line, clipped to its end for multi-line ranges). Positions follow edits until the server sends fresh ones.
- `status.diag`: message of the diagnostic under the primary cursor, else the worst on the cursor line, else `""`.
- `status.diags`: `{e, w}` error and warning counts for the whole document.
- `status.lsp`: language server of the current buffer, or null (scratch buffer, or a language hxgo has no server for):
  `{"name":"rust-analyzer","state":"starting|ready|error|none","detail":"…","progress":"Indexing · 16/21 (std) · 76%"|null}`.
  `name` is the preferred server (the one requests go to). `none` = not installed, `detail` is the install command
  (e.g. `npm i -g pyright`). `error` = it failed to start or died, `detail` says why (its last stderr line when it has one).
  `detail` is `""` while starting or ready. `progress` is the latest active `$/progress` work ("title · message · pct%").
  Changes to this field push a frame on their own, at most 4 per second.
- `status.search`: `{"pattern":"foo","index":2,"total":3}` while a search pattern is set (last `search`, `*`, or one
  restored from the session), else null. `index` is the 1-based match containing the primary selection, 0 if none.
- `sels`: per-line highlighted ranges for **every** selection, clipped to the viewport; `to` exclusive. A selection that
  covers a whole line including its newline gets `to = text.length + 1` so the client can paint the EOL cell.
- `cursors`: the head of each selection (Helix: cursor is the char under the head, block cursor in normal mode, bar in insert).
- `status.sel`: human name of the smallest syntax node covering the primary selection, e.g. `closure_expression` → "closure",
  `macro_invocation` → "macro call", `string_literal` → "string", `line` when it's whole lines, `""` when collapsed.
- `status.msg`: last message, cleared on next command.

**msg** `{"t":"msg","level":"info|warn|error","text":"saved notes-cli/src/main.rs"}` (always followed by a frame)

`hello` and `buffers` are answered to the asking connection only; everything else is pushed to every connection.

**Highlighting runtime.** Grammars (`server/runtime/grammars/*.so`) and queries (`server/runtime/queries/`) are built
by `cargo run --release -p hxgo-editor --bin hxgo-grammars -- server/runtime` (deploy/deploy.sh runs it the first time),
from the same helide-rs commit as helix-core. Without them files still open, just
uncoloured, and `expand_selection` / tree-sitter text objects reply with a `msg`.

**completion** `{"t":"completion","l":5,"from":8,"to":11,"items":[{"label":"to_owned","detail":"fn(&self) -> T","kind":"function"}]}`
answers `complete` (pushed to every connection). `from..to` on line `l` is the typed prefix the item will replace.
Items are filtered by that prefix and sorted (prefix matches first), at most 50. `kind` is one of
`function` `property` `variable` `type` `namespace` `constant` `keyword` `snippet` `file` `text` or null.
The list is tied to the document revision: after any edit `complete_accept` answers `msg` warn "completion is out of
date", so the client re-sends `complete` after each keystroke while its popup is open. Snippet placeholders are stripped.

**hover** `{"t":"hover","text":"```rust\nfn main()\n```\n\ndocs…"}` (markdown) answers `cmd hover`.

**buffers** `{"t":"buffers","items":[{"id":3,"path":"…","name":"main.rs","project":"notes-cli","modified":false,"current":true}]}`
(`path` is `""` and `project` null for a scratch buffer). The same list, without `"t"`, is at **`GET /api/buffers`** for the
quick switcher; switch with `{"t":"switch","id":N}` on `/ws/edit`.

**Language servers.** The editor starts language servers itself (stdio, one per project root and server) when a file
of that language opens, and syncs the full text every 250 ms after edits. A server that is not installed is skipped
quietly; the file still opens with highlighting. Covered: Rust, TypeScript/JavaScript (+ TSX/JSX), HTML, CSS/SCSS,
JSON, Python, Zig, Markdown, Go. All of these are installed on datacenter (the npm ones with `--prefix ~/.local`, since
npm's global prefix there needs root):

| language | server | install |
|---|---|---|
| Rust | rust-analyzer | `rustup component add rust-analyzer` |
| TS / JS | TypeScript 7 (`tsc --lsp`) or typescript-language-server | `npm i -g typescript` (7.x has the built-in server) — or `npm i -g typescript-language-server typescript@5` |
| HTML, CSS, JSON | vscode-langservers-extracted | `npm i -g vscode-langservers-extracted` |
| Python | pyright (preferred), basedpyright, pylsp, ruff | `npm i -g pyright` (ruff, if installed, adds lint diagnostics) |
| Zig | zls | release tarball from github.com/zigtools/zls (needs a matching `zig` on PATH) |
| Markdown | marksman (links, headings, references) | `marksman-linux-x64` release from github.com/artempyanykh/marksman |
| Go | gopls | `go install golang.org/x/tools/gopls@latest` |

Restart hxgo after installing a server. Roots: the topmost folder under the project with a root marker
(`Cargo.toml`, `package.json`, `pyproject.toml`, `build.zig`…), else the project folder.

**reloaded** — not a separate msg: when a file changes on disk (opencode edited it) and the buffer is unmodified,
the server reloads it and pushes a frame plus `msg` "reloaded main.rs". If the buffer is modified it sends a `msg` warn
"main.rs changed on disk (:reload to take theirs)".

### Optimistic typing (client)
On `input`, the client splices the text into its local copy of the cursor line and moves its local cursor, then
sends. When a frame with `ack >= seq` arrives it replaces local state wholesale. Frames with lower `ack` are applied
only if no local edits are pending. This keeps typing instant over the tailnet.

---

## 2. Services — HTTP JSON under `/api`

Errors: non-2xx with `{"error":"…"}`.

### Projects and files
- `GET /api/projects` → `{"root":"/mnt/datapool/4/sourcecode","projects":[{"name":"notes-cli","git":true,"modified":1714…}]}` (sorted by recent)
- `POST /api/projects` `{"name":"weather-bot","git":true}` → creates folder (+ `git init`), returns the project.
- `GET /api/tree?project=notes-cli` → nested tree, gitignored + `.git` + `target` + `node_modules` hidden:
  `{"name":"notes-cli","path":"notes-cli","dir":true,"git":"M","children":[{"name":"src","path":"notes-cli/src","dir":true,"git":"M","children":[…]},{"name":"Cargo.toml","path":"notes-cli/Cargo.toml","dir":false,"git":"M"}]}`
  `git` = `M` modified, `A` added/untracked, `D` deleted, `C` conflict, null clean. A folder carries `M` if anything under it does.
- `GET /api/find?q=mai&project=notes-cli&limit=50` → fuzzy (nucleo) over all non-ignored files of the project
  (or across all projects + project names when `project` is omitted):
  `{"items":[{"path":"notes-cli/src/main.rs","score":123,"indices":[4,5,6]}]}` (`indices` = matched char positions in `path` for highlighting).
- `GET /api/grep?q=needle&project=notes-cli&limit=200` → text inside files, through ripgrep (like helide's `space /`):
  a regex with smart case, or the plain text when `q` isn't a valid regex (`"literal":true`). Honors `.gitignore`,
  skips `.git`, `target`, `node_modules` and the trash, at most 20 lines per file and `limit` lines (1-1000), 8 s.
  Without `project` it searches every project.
  `{"items":[{"path":"notes-cli/src/main.rs","line":4,"col":10,"text":"    let x = needle();","ranges":[[12,18]]}],"truncated":false,"literal":false}`
  (`line` 0-based; `col` and `ranges` in UTF-16 units of `text`). 501 when the server has no `rg`.
- `GET /api/raw?path=proj/img/logo.png` → the file's bytes with an image content type (png, jpg, gif, webp, avif,
  bmp, ico, svg; anything else `application/octet-stream`), at most 25 MB, with
  `Content-Security-Policy: … sandbox` so a file can never run as a page on hxgo's origin. The image viewer fetches it
  with the `X-Hxgo` header and shows it from a blob URL.
- `POST /api/upload?name=photo.png[&to=proj/dir]` with the file as the body (at most 25 MB): `to` puts it in that
  project folder, never overwriting (`photo-1.png`…), reply `{"wire","size"}`. Without `to` it goes to
  `<data>/uploads/<ms>-<name>` for the agents, reply `{"path":"/abs/…","size"}`; uploads older than 7 days are removed.
  The name is cut to its last part, with anything but letters, digits, `-`, `_` and `.` turned into `-`.
  The Agent panel pastes the absolute path as a bracketed paste: claude shows `[Image #1]`, opencode `[Image 1]`.
- `GET /api/stats?path=proj[/dir]` → code stats of a folder from `scc`, the same numbers helide's file tree shows:
  `{"langs":[{"name":"Rust","code":4198}],"files":18,"code":4578,"bytes":202366,"cost":135389.1,"months":6.43,"people":1.87,"llmCost":3.04,"llmSeconds":1987.4,"llmReviewHours":0.77}`
  (`cost`/`months`/`people` are scc's COCOMO estimate for a team, the `llm…` ones its LOCOMO estimate for a model).
  Build and dependency folders are left out, as in helide (`server/services/src/stats.rs`, keep in step). 422 with the
  reason when scc is missing or fails.
- `POST /api/file` `{"path":"proj/src/new.rs"}` creates an empty file (and parents). `POST /api/mkdir` `{"path":…}`.
- `POST /api/rename` `{"from":…,"to":…}`, `POST /api/delete` `{"path":…}` (moves to recycle-ish `.hxgo-trash/` in the project, never hard deletes).

### Git (shells out to `git` in the project folder)
- `GET /api/repos` → the git repos among the projects (depth 1 under the root, folders with a `.git`), most recently
  modified first, for the Git panel's repo picker:
  `{"root":"/mnt/datapool/4/sourcecode","repos":[{"name":"hxgo","branch":"main","upstream":"origin/main","ahead":0,"behind":0,"changes":3,"modified":1714…}]}`
  (`changes` = number of changed files, `modified` = folder mtime in ms). A repo whose status can't be read still
  appears, with `branch`/`upstream` null, zero counts and an `"error"` string.
- `GET /api/git?project=p` →
  `{"branch":"main","upstream":"origin/main","ahead":1,"behind":0,"files":[{"path":"src/main.rs","status":"M","staged":true,"unstaged":false,"add":6,"del":1}],"log":[{"hash":"a3f9c1e","subject":"read file from arg","when":"2h"}]}`
  (`log` = last 10, `when` short relative; `add`/`del` from `git diff --numstat` staged+unstaged combined.)
- `POST /api/git/stage` `{"project","paths":[…]}` / `POST /api/git/unstage` (same)
- `POST /api/git/discard` (same) throws away each file's changes, staged and unstaged: back to `HEAD`, or removed
  (index and disk) when `HEAD` doesn't have it. The current file is copied into `<project>/.hxgo-trash/` first.
  `.` is refused.
- `GET /api/git/hunks?project&path` → the file's changes cut into hunks, like helide's git panel:
  `{"unstaged":[{"header":"@@ -1,2 +1,2 @@","lines":["-a","+A"," b"],"patch":"diff --git …"}],"staged":[…]}`. Each `patch`
  is the file header plus that hunk, ready for `git apply`.
- `POST /api/git/hunk` `{"project","patch","action":"stage"|"unstage"}` → `git apply --cached [-R]` with that patch.
  A `patch` that isn't one of the above is refused.
- `GET /api/git/branches?project` → `{"current":"main","local":[{"name","upstream","when","current"}],"remote":[{"name":"origin/x","when","remote":true}]}`:
  local branches newest first, then remote branches with no local branch of the same name.
- `POST /api/git/checkout` `{"project","branch","create":false}` switches (`origin/x` becomes a local `x` tracking it);
  `create:true` makes a new branch from here. git's own refusal (uncommitted changes in the way) comes back as the error.
- `POST /api/git/stash` `{"project","action":"push"|"pop","message"?}`: push takes every change, untracked files
  included; pop applies the latest. `GET /api/git` lists them as `"stashes":[{"ref":"stash@{0}","subject":"…"}]`.
- `POST /api/git/commit` `{"project","message","amend":true}` folds the staged changes into the last commit; with an empty
  `message` it keeps the old one (`--amend --no-edit`).
- `POST /api/git/undo` `{"project"}` → `reset --soft HEAD~1`: the last commit goes, its changes stay staged; reply
  `{"ok","subject"}`. Refused for the first commit and once the commit is on the upstream.
- `GET /api/git/blame?project&path&line` (1-based) → `{"blame":{"hash","author","when","summary"}}`, or `{"blame":null}` for a line that
  isn't committed or a file that isn't tracked. The status bar asks for the cursor's line while the buffer has no unsaved edits.
- `GET /api/git/show?project&hash` → one commit: `{"hash","author","when","subject","body","files":[{"path","status","add","del"}]}`
  (a merge lists what it brought in, against its first parent). With `&path=` → `{"diff"}`, that file's change in it.
- `POST /api/git/push` sets the upstream (`push -u origin HEAD`) on a branch's first push.
- `POST /api/git/commit` `{"project","message"}` → `{"hash":"…"}`
- `POST /api/git/push` / `POST /api/git/fetch` / `POST /api/git/pull` `{"project"}` → `{"ok":true,"output":"…"}`
- `GET /api/git/diff?project=p&path=src/main.rs` → `{"diff":"unified diff text"}`
After any mutating call publish `Event::GitChanged`.

### Quick switcher — `POST /api/switch`
`{"q":"mai","limit":50,"extra":[{"kind":"buffer","label":"main.rs",…}]}` → `{"items":[{"kind","label","score","indices",…}]}`,
fuzzy-ranked over the `extra` items (the UI passes open buffers from `GET /api/buffers`), git repos and files.
Extra fields on an item are passed through.

### UI state — `/api/state`
A JSON object the UI owns (open panel, selected repo, tabs…), stored server-side in `<data>/ui-state.json`.
`GET /api/state` returns it (`{}` at first). `PUT` with an object replaces it; `PATCH` with an object sets top-level keys,
a `null` value deletes that key. Max 256 KB. `<data>` = `HXGO_DATA`.

### Live events — `GET /ws/events` (WebSocket, server → client JSON)
`{"t":"fs_changed","paths":["notes-cli/src/main.rs"]}` (debounced 150 ms, ignored dirs filtered),
`{"t":"git_changed","project":"notes-cli"}`, `{"t":"saved","path":"…"}`. The UI refreshes tree/git when it sees these.

---

## 3. Terminals — `GET /ws/pty?id=1&project=notes-cli[&kind=pwsh|opencode|claude]`

Terminals are **persistent server-side** and keyed by `id` (1-32 of `[A-Za-z0-9_-]`, at most 12 live). Connecting to a
live id reattaches and first replays the last 1 MB of output. A new id, or one whose process exited, spawns:
- `kind=pwsh` (default; the wire name is historical): the shell, `HXGO_SHELL` or fish, as
  `fish -i -C "source <runtime>/hxgo-profile.fish"`, in the project folder (or root). On Windows it is pwsh with
  `hxgo-profile.ps1`.
- `kind=opencode` / `kind=claude`: the real **opencode** or **claude TUI** (found via `HXGO_OPENCODE` / `HXGO_CLAUDE`, PATH,
  `~/.local/bin`, `~/.bun/bin`, `~/.opencode/bin`) with cwd = the projects root, always; `project` is ignored. This is
  the Agent panel (ids `agent` and `claude`).
All run in a pty with `TERM=xterm-256color`, `COLORTERM=truecolor`.

**Terminals survive an hxgo restart.** Every 2 s the server saves live terminals (id, kind, project, last OSC 7 cwd)
and their scrollback to `<data>/terminals/`. On start it respawns each with the same id in that folder, preloaded with
the old scrollback and a dim `--- hxgo restarted ---` line. Exited or killed terminals are forgotten.

`GET /api/shells` → `[{"id":"1","kind":"pwsh","project":"notes-cli","title":"fish · notes-cli","name":"~/code/notes-cli","alive":true}]`
(`name` = the last window title the program set with OSC 0/2: fish's folder or command, claude's conversation summary,
opencode's session; leading status glyphs stripped. Agent sessions beyond the first of a kind use ids `claude-2`, `opencode-2`…)
(agents: `kind:"opencode"` or `"claude"`, the same `title`, `project:null`). `POST /api/shells/kill` `{"id"}` kills it and removes it.

Client → server (text frames, JSON): `{"i":"data"}` input, `{"r":[cols,rows]}` resize, `{"redraw":true}` (agents only: the server sends a blank screen in the TUI's current modes, then nudges the size so it repaints everything). Binary frames are raw input.
Input that arrives within 250 ms after a resize is held and then written in order (a redraw can otherwise eat a key).
Server → client: **binary frames** of raw output bytes (feed to xterm as `Uint8Array`). When the process exits the
client gets `\r\n[process exited]\r\n` and a Close; the next connect with that id starts a fresh one.

The shell sends **FinalTerm / OSC 133 marks** so the client can cut output into command blocks. fish 4 sends them
itself; hxgo's profile (`server/services/src/fish-marks.fish`, written to the runtime folder at startup) adds the
folder and a short prompt, and switches off auto-pairing plugins, since the phone sends whole command lines:
- `ESC]133;A[;params] ST` prompt start, `ESC]133;B ST` prompt end (input starts)
- `ESC]133;C;cmdline_url=<url-encoded command line> ST` command output starts
- `ESC]133;D;<exit> ST` command finished with its exit code
- `ESC]7;file://<host><cwd> ST` current directory on each prompt
ST = `ESC \` or BEL. The prompt stays short: `<folder>> `. pwsh on Windows sends the command line separately, as
`ESC]633;E;<commandline> ST` right before C, with a `PS <folder>> ` prompt; the client reads either.

## 4. Agent

The Agent panel is the opencode or claude TUI in a terminal: `/ws/pty?id=agent&kind=opencode` or `/ws/pty?id=claude&kind=claude` (section 3); the header switches between them. There is no
`/agent/*` HTTP proxy any more; opencode runs its own server inside the TUI process.
