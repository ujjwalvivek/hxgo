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

## What it does

<table>
<tr>
<td width="33%"><img src="docs/media/editor.png" alt="The two-thumb pad"></td>
<td width="33%"><img src="docs/media/search-text.png" alt="Search inside files"></td>
<td width="33%"><img src="docs/media/hunks.png" alt="Staging hunks"></td>
</tr>
<tr>
<td><b>Two-thumb pad.</b> The left thumb moves, the right thumb acts; the keyboard stays down until you type.</td>
<td><b>Search inside files.</b> Matching lines by file, in this repo or all of them. Tap one to open it there.</td>
<td><b>Git.</b> Stage hunk by hunk, commit or amend, branches, stash, and any commit's details.</td>
</tr>
<tr>
<td width="33%"><img src="docs/media/terminal.png" alt="Terminal blocks"></td>
<td width="33%"><img src="docs/media/agent-sessions.png" alt="Agent sessions"></td>
<td width="33%"><img src="docs/media/preview.png" alt="Markdown preview"></td>
</tr>
<tr>
<td><b>Terminal.</b> fish on the server; each command folds into a block that passes or fails.</td>
<td><b>Agents.</b> claude and opencode in one tap, several sessions named by themselves, images into the prompt.</td>
<td><b>Markdown preview.</b> The open file rendered, unsaved edits included.</td>
</tr>
</table>

**The editor.** Real Helix behaviour from `helix-core`: motions, multiple selections, text objects, undo, tree-sitter highlighting for about 20 languages.
- A two-thumb pad: the left thumb moves, the right thumb acts, and the keyboard stays down until you type.
- `A-o` grows the selection up the syntax tree, from string to call to closure, and the status bar names what's selected.
- Insert mode puts a row of code keys on the iOS keyboard; what you type shows at once and syncs in the background.
- Language servers (Rust, TypeScript, Python, Go, HTML, CSS, JSON, Zig, Markdown): diagnostics, completion, hover, go to definition.
- Git diff bars in the gutter, and blame for the cursor's line in the status bar.
- Tap the file name for the open files; swipe sideways to move between them.
- Find and replace, a Markdown preview, helide's `:unwrapmd`, and `:log-open` for the server's log.

**Getting around.** `spc` opens one search over open files, every file, repos and commands. The Files panel has the project tree with git marks, search inside files, uploads from the phone, and helide's code stats for the folder in view. Images open in a viewer with pinch-zoom.

**Git.** Pick a repo, stage hunk by hunk, commit or amend, push and pull, switch or create branches, stash, discard a file, open any commit, and undo the last one while it isn't pushed.

**Terminal.** Persistent fish shells on the server. Each command folds into a block that passes or fails, and an error's `file:line` opens in the editor.

**Agent.** The real claude and opencode TUIs, running on the server. Switch between them in one tap, keep several sessions named by themselves, and paste or pick images into the prompt.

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

## License

MIT, see [LICENSE](LICENSE).

<p align="center"><img src="media/svg/hxgo.svg" alt="" width="48"></p>
