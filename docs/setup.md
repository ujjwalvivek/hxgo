# Setting up hxgo

hxgo runs on datacenter as the user service `hxgo`, next to helide-web, and opens the same code folder, `/mnt/datapool/4/sourcecode`. It is built on marchy and copied over.

## 1. Where everything is

| Piece | Where |
|---|---|
| Binary, web app, grammars | datacenter `~/Homelab/hxgo` (`hxgo`, `web/`, `runtime/`) |
| Start script | `~/Homelab/hxgo/run.sh`, from `deploy/run.sh` |
| Service | `~/.config/systemd/user/hxgo.service`, from `deploy/hxgo.service`, copied to `~/Homelab/units` |
| State (buffers, terminals, UI) | `~/.local/share/hxgo` |
| Phone URL | `https://datacenter.<tailnet>.ts.net:8446`, and `http://hxgo.home`, a Caddy redirect to it |
| Logs | `journalctl --user -u hxgo` |

`tailscale serve --bg --https=8446 http://127.0.0.1:8787` puts it on the tailnet; the setting survives reboots. run.sh takes the login shell's PATH, because at boot the service starts before the desktop login gives systemd its PATH, and the agents, fish and the language servers would not be found.

## 2. Build and deploy

On marchy you need Rust, Node 20.19+ or 22.12+, git and a C compiler (for the tree-sitter grammars). datacenter needs nothing extra.

```
deploy/deploy.sh             # build what changed, copy, restart the service
deploy/deploy.sh --grammars  # also rebuild the grammars
```

It builds the web app, the server and (the first time, or with `--grammars`) the grammars into `server/runtime`, copies them to datacenter, restarts `hxgo` and makes sure `tailscale serve` has it on 8446. The binary needs glibc 2.39 at most; datacenter has 2.43.

A restart brings back the open buffers and terminals, but whatever was running inside a terminal is lost, so save first.

The grammars are built by `cargo run --release -p hxgo-editor --bin hxgo-grammars -- server/runtime`, from the same helide-rs commit as helix-core: Rust, TOML, JavaScript, TypeScript, TSX, JSON, Python, Go, HTML, CSS, Markdown, Bash, PowerShell, YAML, C, Svelte and SQL, plus helpers for comments, regex and JSDoc. Name grammars after the folder to build only those.

### Releases

Pushing a `v*` tag runs `.github/workflows/release.yml`: it builds one self-contained Linux binary, `hxgo-linux-x86_64`, with the web app and the grammars inside (`--features embed`), and attaches it to the GitHub release with `RELEASE_NOTES.md` as the text. That binary unpacks its grammars into `~/.cache/hxgo` on first start and needs only `HXGO_ROOT` and the Tailscale setup. datacenter runs the unpacked layout from deploy.sh instead.

## 3. Your projects

Every sub-folder of `HXGO_ROOT` is a project. On datacenter that is the sourcecode folder: every GitHub repo, kept fresh by the hourly sourcecode-sync, the same folder helide-web opens. The Files panel lists them all and the Git panel lists the git repos. **New project** in the Files panel creates a folder, with `git init` if you want it.

## 4. Open it on the phone

1. Turn Tailscale on on the phone.
2. Open `http://hxgo.home` (or the ts.net URL) in Safari.
3. Tap **Share > Add to Home Screen > Add**.
4. Launch hxgo from the home screen. It opens full screen on the paper splash, then shows the editor right where you left it.

hxgo opens only on phones. A tablet or desktop browser gets a "hxgo runs on a phone" notice and never connects, so it can't take the session from your phone. During development, add `?anysize` to the URL to skip the check.

### One device at a time

Only one phone drives hxgo at a time. If you open it on a second device, that device shows **hxgo is open on another device**. Tap **use it here** to take over. The first device then shows **hxgo moved to another device**. Your buffers, terminals and panels stay on the server and carry over unchanged. If a device closes hxgo, the server frees its slot after 30 seconds.

### hxgo and helide-web on the same file

Both edit the same files. Neither overwrites the other: helide refuses `:w` when the file changed on disk since it last read it, and hxgo does the same ("changed on disk since it was opened"). Use `:w!` to keep yours or `:reload` to take theirs. hxgo also warns as soon as a file changes under unsaved edits, and reloads files with no unsaved edits by itself.

## 5. Terminals and the agent

Terminals run fish (`HXGO_SHELL` picks another shell). fish 4 already sends the OSC 133 marks the command blocks are cut from; hxgo's profile, `server/services/src/fish-marks.fish`, runs after your own config and adds the folder (OSC 7) and a short prompt. It also switches off auto-pairing plugins such as fish-autopair in hxgo's shells, because the phone sends a whole command line at once and they would close every bracket twice.

The Agent panel runs the real opencode or claude TUI from the code folder. Tap the name in its header to switch; each keeps its own session. They are found on PATH, in `~/.local/bin`, `~/.bun/bin` or `~/.opencode/bin`, or set with `HXGO_OPENCODE` and `HXGO_CLAUDE`.

## 6. Language servers

The editor starts a language server when you open a file in that language, if the server is installed. Without one, the file still opens with highlighting. All of these are installed on datacenter. npm's global prefix there is `/usr/local`, which needs root, so the npm servers live under `~/.local` (`npm i -g --prefix ~/.local …`), whose `bin` is on PATH.

| Language | Server | Install |
|---|---|---|
| Rust | rust-analyzer | `rustup component add rust-analyzer` |
| TypeScript, JavaScript, TSX, JSX | typescript-language-server with TypeScript | `npm i -g --prefix ~/.local typescript typescript-language-server` |
| HTML, CSS, SCSS, JSON | vscode-langservers-extracted | `npm i -g --prefix ~/.local vscode-langservers-extracted` |
| Python | pyright (preferred), basedpyright, pylsp or ruff | `npm i -g --prefix ~/.local pyright` |
| Go | gopls | `go install golang.org/x/tools/gopls@latest` |
| Zig | zls | the release from github.com/zigtools/zls, with a matching zig (both in `~/.local/opt`, linked from `~/.local/bin`) |
| Markdown | marksman | the `marksman-linux-x64` release from github.com/artempyanykh/marksman, in `~/.local/bin` |

If ruff is installed, it adds lint diagnostics for Python. Restart hxgo after installing a server.

Each server runs from the topmost folder in the project that has a root marker (`Cargo.toml`, `package.json`, `pyproject.toml`, `go.mod`, `build.zig` and so on), or else from the project folder.

## 7. Configuration

run.sh sets the first five.

| Variable | On datacenter | Meaning |
|---|---|---|
| `HXGO_ROOT` | `/mnt/datapool/4/sourcecode` | The folder of projects (default `~/.devlogs`) |
| `HXGO_PORT` | `8787` | Local port, loopback only |
| `HXGO_RUNTIME` | `~/Homelab/hxgo/runtime` | Grammars and queries |
| `HXGO_WEB` | `~/Homelab/hxgo/web` | The built web app |
| `HXGO_DATA` | `~/.local/share/hxgo` | Where the editor session, terminals and UI state are saved |
| `HXGO_DEV` | `0` | `1` skips the Tailscale identity check. Not allowed on 8787. |
| `HXGO_HOSTS` | (unset) | Extra hostnames hxgo answers to, comma-separated, such as a Tailscale IP |
| `HXGO_ALLOW` | (unset) | Tailscale logins allowed in, comma-separated. Unset means anyone on the tailnet. |
| `HXGO_SHELL` | `fish` | Shell for terminals |
| `HXGO_OPENCODE`, `HXGO_CLAUDE` | (search) | Paths to the agents |
| `RUST_LOG` | `info` | Server log level |

## 8. Security

- The server binds to `127.0.0.1` only. Nothing on the LAN can reach it.
- `tailscale serve` provides HTTPS and adds `Tailscale-User-Login` to each request. hxgo refuses requests without it. Use `HXGO_ALLOW` to limit access to your own login if you share the tailnet.
- **Host check:** hxgo answers only to the machine's `*.ts.net` name, `localhost`, `127.0.0.1` and anything in `HXGO_HOSTS`. This blocks DNS rebinding.
- **Origin guard:** API calls need the `X-Hxgo: 1` header and a same-origin `Origin` header. WebSockets need a matching `Origin`, and cross-site requests are refused. Other web pages open in your browser can't drive hxgo.
- **Don't use `tailscale funnel`** for hxgo. It would put a shell on datacenter on the public internet.
- Deleting a file from the Files panel moves it to `.hxgo-trash/` in that project. Nothing is hard-deleted.

## 9. Tests

Unit tests, from `server/` (the services tests start a real fish under a pty):

```
cargo test --workspace
HXGO_TEST_RUNTIME="$PWD/runtime" cargo test -p hxgo-editor   # with grammars, for the highlighting tests
```

The end-to-end suite runs with Playwright against its own hxgo on port 8799, with throwaway fixture projects and its own `HXGO_DATA`. It never touches the live instance or your session. Build the web app and the server first.

```
cd tests/e2e
npm ci
npx playwright test                       # everything, in WebKit
npx playwright test --project=protocol    # server only, no browser
npx playwright test --project=iphone-15   # one phone size (also iphone-se, iphone-15-pro-max)
npx playwright show-report
```

On marchy, where Playwright's WebKit isn't installed, run the phone sizes in Helium instead: `HXGO_E2E_BROWSER=chromium HXGO_E2E_BROWSER_PATH=/opt/helium-browser-bin/helium`. Set `HXGO_E2E_LSP=1` and `HXGO_E2E_AGENT=1` to include the rust-analyzer and opencode tests. [tests/e2e/README.md](../tests/e2e/README.md) has every option.

### Working on the UI without the server

```
cd web
npm run build && PORT=8851 npm run mock   # canned server; 8790 is taken by powerpaneld on marchy
HXGO_TARGET=http://127.0.0.1:8851 npx vite --host 127.0.0.1   # Vite with hot reload, proxying to the mock
CHROME=/opt/helium-browser-bin/helium URL=http://127.0.0.1:8851/ npm run shots   # screenshots of every screen
```

`LAG=600 npm run mock` adds latency so you can watch the local typing echo. The mock holds the one-device slot for 30 seconds after a run and remembers UI state, so restart it between screenshot runs.

## 10. Troubleshooting

| Symptom | Fix |
|---|---|
| `401 open hxgo through tailscale serve` | You reached the port directly. Use the ts.net URL or hxgo.home. |
| `403 not allowed` | Your login isn't in `HXGO_ALLOW`. |
| `403` with a host or origin error | You opened hxgo by an IP or name it doesn't know. Add it to `HXGO_HOSTS`. |
| `401` even through the ts.net URL | Tailscale sends identity headers only for normal user devices. Tagged devices and devices shared in from another tailnet don't get them. |
| Phone can't load the URL | Check that Tailscale is on in the phone, and that `tailscale serve status` on datacenter shows `:8446` proxying to `http://127.0.0.1:8787`. |
| "hxgo runs on a phone" | You opened it on a tablet or desktop. Use a phone, or add `?anysize` while developing. |
| "hxgo is open on another device" | Tap **use it here**. |
| The splash says server not reachable | hxgo isn't running or Tailscale is off. Check `systemctl --user status hxgo` on datacenter and tap **retry**. |
| A spinning counter in the status line | Edits are waiting for the server. They're saved on the phone and are sent when it reconnects. |
| No colours for a file | Its grammar isn't built. Run `deploy/deploy.sh --grammars`. |
| "no language server installed for …" | Install one from [section 6](#6-language-servers) and restart hxgo. |
| `:w` says the file changed on disk | Someone (helide-web, an agent, git) saved it after you opened it. `:reload` to take theirs, `:w!` to keep yours. |
| Agent says offline | Install the agent, or set `HXGO_OPENCODE` / `HXGO_CLAUDE`, then tap the restart button in the Agent header. |
| Old version after an update | Swipe the home screen app away and reopen it. |
