<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="media/svg/hxgo-wordmark-dark.svg">
    <img src="media/svg/hxgo-wordmark.svg" alt="hxgo" width="360">
  </picture>
</p>

<p align="center"><b>A modal editor, on the go.</b><br>Helix editing on your phone, powered by your PC.</p>

<p align="center">
  <a href="docs/setup.md">Setup</a> ·
  <a href="docs/keymap.md">Keymap</a> ·
  <a href="docs/architecture.md">Architecture</a> ·
  <a href="PROTOCOL.md">Protocol</a>
</p>

<p align="center"><img src="docs/media/hero.png" alt="hxgo on a phone: editor, quick switcher, git, terminal and agent" width="100%"></p>

---

hxgo turns a phone into a real code editor. It is helide-web's counterpart for the phone: a single Rust program on the home server runs the Helix editing engine, the language servers, git, fish, opencode and claude. The phone opens it over Tailscale as a home-screen app that only draws the screen and sends taps. You edit with two thumbs on an on-screen pad, and the iOS keyboard comes up only when you're typing.

There's no `contenteditable` and nothing for iOS to zoom into or scroll away. Everything lives on the server, so you can close the app, lose signal or restart the server and come back to exactly where you were.

## The editor

<table>
<tr>
<td width="33%"><img src="docs/media/editor.png" alt="Normal mode with the two-thumb pad"></td>
<td width="33%"><img src="docs/media/grow.png" alt="Selection grown to the enclosing closure"></td>
<td width="33%"><img src="docs/media/insert.png" alt="Insert mode with the code key row"></td>
</tr>
<tr>
<td><b>Two-thumb pad.</b> Your left thumb moves, your right thumb acts. Tapping the pad never raises the keyboard.</td>
<td><b>Grow and shrink.</b> <code>A-o</code> climbs the syntax tree, from string to call to closure to statement, and the status line names what you have selected.</td>
<td><b>Insert mode.</b> A scrolling row of code keys sits on the iOS keyboard. What you type shows up at once and syncs to the server in the background.</td>
</tr>
</table>

- Real Helix behaviour from `helix-core`: motions, multiple selections, text objects, undo and redo, tree-sitter highlighting for about 20 languages.
- Language servers for Rust, TypeScript and JavaScript, Python, HTML, CSS, JSON, Zig and Markdown, with diagnostics, completion, hover docs and go to definition.
- Git diff bars in the gutter, with diagnostics marked beside them.
- Swipe sideways across the code to switch buffers, or tap the file name for the list of open files. Every key gives a light haptic tick.
- Markdown preview, images in a viewer with pinch-zoom, and helide's `:unwrapmd`.

## Get anywhere with `spc`

<table>
<tr>
<td width="33%"><img src="docs/media/switcher.png" alt="Quick switcher"></td>
<td width="33%"><img src="docs/media/key-grid.png" alt="Space menu key grid"></td>
<td width="33%"><img src="docs/media/files.png" alt="Files panel"></td>
</tr>
<tr>
<td><b>Quick switcher.</b> One fuzzy search over open buffers, files, repos and commands, ranked on the server.</td>
<td><b>Key grid.</b> Every Helix command that doesn't fit on the pad, including text objects.</td>
<td><b>Files.</b> Every repo in the code folder (the same one helide-web opens), with git markers, fuzzy find, search inside files, uploads from the phone and helide's code stats.</td>
</tr>
</table>

## Git, terminal and agent

<table>
<tr>
<td width="33%"><img src="docs/media/git.png" alt="Git panel"></td>
<td width="33%"><img src="docs/media/terminal.png" alt="Terminal with command blocks"></td>
<td width="33%"><img src="docs/media/agent.png" alt="opencode agent"></td>
</tr>
<tr>
<td><b>Git.</b> Pick a repo, stage hunk by hunk, commit or amend, push and pull, switch branches, stash, and open any commit.</td>
<td><b>Terminal.</b> Persistent fish shells on the server. Each command folds into a block that passes or fails, and an error's <code>file:line</code> opens in the editor.</td>
<td><b>Agent.</b> The real claude or opencode TUI, running on the server. Several sessions, named by themselves; paste or pick images straight into the prompt.</td>
</tr>
</table>

## Reading, searching and the rest

<table>
<tr>
<td width="33%"><img src="docs/media/search-text.png" alt="Search inside files"></td>
<td width="33%"><img src="docs/media/preview.png" alt="Markdown preview"></td>
<td width="33%"><img src="docs/media/image.png" alt="Image viewer"></td>
</tr>
<tr>
<td><b>Search inside files.</b> Matching lines grouped by file, in this repo or all of them, like helide's <code>space /</code>. Tap a line to open it there.</td>
<td><b>Markdown preview.</b> The open file rendered, unsaved edits included. Links into the project open the file.</td>
<td><b>Images.</b> Open in a viewer: pinch to zoom, drag to pan, double-tap, swipe down to close.</td>
</tr>
<tr>
<td width="33%"><img src="docs/media/hunks.png" alt="Hunks"></td>
<td width="33%"><img src="docs/media/commit.png" alt="Commit details"></td>
<td width="33%"><img src="docs/media/stats.png" alt="Code stats"></td>
</tr>
<tr>
<td><b>Hunks.</b> Stage or unstage each change on its own, discard a file with two taps, stash and pop, switch branches.</td>
<td><b>Commits.</b> Tap one in the history for its message and files, and a file for its diff. Amend, or undo the last commit while it isn't pushed.</td>
<td><b>Code stats.</b> helide's scc numbers for the folder in view: lines per language, and what a team or a model would take.</td>
</tr>
<tr>
<td width="33%"><img src="docs/media/agent-sessions.png" alt="Agent sessions"></td>
<td width="33%"><img src="docs/media/upload.png" alt="Upload sheet"></td>
<td width="33%"><img src="docs/media/open-files.png" alt="Open files"></td>
</tr>
<tr>
<td><b>Agent sessions.</b> CLAUDE and OPENCODE in one tap, and every session listed under its own name.</td>
<td><b>Images in.</b> Photos, camera, files or the clipboard, for the agent or a folder. Pasting an image works anywhere.</td>
<td><b>Open files.</b> Tap the file name for every open file, to switch or close.</td>
</tr>
</table>

## Built to stay out of your way

- **Nothing is lost.** Buffers, unsaved text, selections, terminals and which panel was open all live on the server and survive a page reload or a server restart.
- **Typing never waits.** Edits made offline are queued on the phone and replayed exactly once when it reconnects. A small counter in the status line shows edits that are still waiting.
- **One device at a time.** If you open hxgo somewhere else, the first device steps aside, and **use it here** takes it back.
- **Phone only.** Tablets and desktops get a notice instead of the editor, so they can't take the session from your phone.
- **Private by default.** The server listens on loopback only, and Tailscale provides HTTPS and identity. Requests from other origins and hosts are refused.

## Quick start

hxgo runs on datacenter, next to helide-web. From a checkout on marchy:

```
deploy/deploy.sh
```

It builds the web app, the server and (the first time) the grammars, copies them to `~/Homelab/hxgo` on datacenter, restarts the `hxgo` user service and makes sure `tailscale serve` has it on port 8446. Open `https://datacenter.<tailnet>.ts.net:8446`, or `http://hxgo.home`, in Safari on the phone and choose **Share > Add to Home Screen**.

Read [docs/setup.md](docs/setup.md) for the details.

## Docs

| | |
|---|---|
| [Setup](docs/setup.md) | Install, build, run, Tailscale, the home screen, language servers, configuration, tests, troubleshooting |
| [Keymap](docs/keymap.md) | The pad, the key grid, the switcher, the insert row, terminal and agent keys, `:` commands |
| [Architecture](docs/architecture.md) | How the server and the phone fit together, persistence, security and the design rules |
| [Ideas](docs/ideas.md) | What hxgo could pick up next, checked against real use |
| [Protocol](PROTOCOL.md) | The wire protocol, which is the source of truth |

## Stack

Rust with `axum`, `helix-core` from the [helide-rs](https://github.com/ujjwalvivek/helide-rs) fork, `portable-pty`, `notify`, `nucleo` and `imara-diff`. Svelte 5 and Vite on the phone, with xterm.js for the terminals. The theme is paper, helide-web's, with rose as a second theme, in JetBrains Mono Nerd Font.

<p align="center"><img src="media/svg/hxgo.svg" alt="" width="48"></p>
