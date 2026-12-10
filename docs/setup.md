# Setting up hxgo

## On datacenter (current)

hxgo runs on datacenter as the user service `hxgo`, next to helide-web, and opens the same code folder, `/mnt/datapool/4/sourcecode`.

| Piece | Where |
|---|---|
| Binary, web app, grammars | `~/Homelab/hxgo` (`hxgo`, `web/`, `runtime/`) |
| Start script | `~/Homelab/hxgo/run.sh`, from `deploy/run.sh` |
| Service | `~/.config/systemd/user/hxgo.service`, from `deploy/hxgo.service`, copied to `~/Homelab/units` |
| State (buffers, terminals, UI) | `~/.local/share/hxgo` |
| Phone URL | `https://datacenter.<tailnet>.ts.net:8446` (`tailscale serve --bg --https=8446 http://127.0.0.1:8787`), and `http://hxgo.home`, a Caddy redirect to it |

To update it, run `deploy/deploy.sh` on marchy (add `--grammars` to rebuild the grammars). It builds on marchy and copies the results over; marchy needs Rust, Node and a C compiler, datacenter needs nothing extra. A restart brings back the open buffers and terminals, but a terminal's running program is lost, so save first.

On Linux the terminals run fish (`HXGO_SHELL` picks another shell). fish 4 already sends the OSC 133 marks the command blocks are cut from; `server/services/src/fish-marks.fish` adds the folder (OSC 7) and a short prompt after your own config. The agent tab runs opencode or claude, found on PATH, in `~/.local/bin`, `~/.bun/bin` or `~/.opencode/bin`, or set with `HXGO_OPENCODE` and `HXGO_CLAUDE`. run.sh takes the login shell's PATH, because at boot the service starts before the desktop login gives systemd its PATH.

Logs: `journalctl --user -u hxgo`.

## On Windows (the original setup)

hxgo was first built for a Windows PC. The code still supports it; the rest of this guide takes you from a fresh Windows PC to hxgo on your phone's home screen.

### 1. Prerequisites

#### On the PC

| Tool | Why | Check |
|---|---|---|
| Windows 10 or 11 | ConPTY for terminals | |
| [PowerShell 7](https://aka.ms/powershell) | `run.ps1` needs pwsh 7, and terminals run pwsh | `pwsh -v` |
| [Rust](https://rustup.rs) with the MSVC toolchain | builds the server | `cargo -V` |
| Visual Studio Build Tools, "Desktop development with C++" | the MSVC linker, plus the C compiler for tree-sitter grammars | |
| [Node.js](https://nodejs.org) 20.19+ or 22.12+ | builds the web app (Vite 7) | `node -v` |
| [Git](https://git-scm.com) | pulls `helix-core` and grammar sources, and powers the Git panel | `git --version` |
| [Tailscale](https://tailscale.com/download) | the only way the phone reaches hxgo | `tailscale status` |
| [opencode](https://opencode.ai) (optional) | the Agent panel | `opencode --version` |
| Language servers (optional) | diagnostics, completion, hover, go to definition. See [section 5](#5-language-servers). | |

#### On the phone

Tailscale, signed in to the **same tailnet** as the PC, and Safari. hxgo is built for iPhone. Android phones in Chrome work too.

#### Tailnet settings

`tailscale serve` needs HTTPS certificates. In the [Tailscale admin console](https://login.tailscale.com/admin/dns), turn on:

1. **MagicDNS**
2. **HTTPS Certificates**

### 2. Build and run

```powershell
cd C:\Users\Vivi\.devlogs\hxgo
./run.ps1
```

`run.ps1` does these steps, skipping what's already done:

1. **Web:** `npm ci` (first run only) and `npm run build` in `web/`, which produces `web/dist`.
2. **Grammars:** `server/grammars.ps1` builds the tree-sitter grammars into `server/runtime/grammars/` and syncs the Helix queries, from the same helide-rs commit as `helix-core`. This runs the first time, or when you pass `-Grammars`. It compiles C, so the first run takes a few minutes. The default set is Rust, TOML, JavaScript, TypeScript, TSX, JSON, Python, Go, HTML, CSS, Markdown, Bash, PowerShell, YAML, C, Svelte and SQL, plus helpers for comments, regex and JSDoc. To build only some of them, run `pwsh -File server/grammars.ps1 rust toml`.
3. **Server:** `cargo build --release --bin hxgo`.
4. **Tailscale:** if `tailscale serve` isn't already proxying to the server, runs `tailscale serve --bg --https=443 http://127.0.0.1:8787`, then prints the phone URL.
5. **Old server:** if an older hxgo from this folder still holds the port, stops it. If something else holds the port, it stops and tells you which program.
6. **Start:** runs `server\target\release\hxgo.exe` on `127.0.0.1:8787`.

Leave the window open, because closing it stops hxgo. `tailscale serve --bg` keeps its setting across reboots, so after a reboot you only need to run `./run.ps1` again.

#### Options

| Command | Does |
|---|---|
| `./run.ps1` | Build what changed and start |
| `./run.ps1 -SkipBuild` | Start only |
| `./run.ps1 -Grammars` | Rebuild the grammars |
| `./run.ps1 -Dev` | Skip Tailscale and the identity check, on port **8788**. Open `http://127.0.0.1:8788/?anysize` on the PC. |
| `./run.ps1 -Root D:\code` | Use another projects folder. The default is `%USERPROFILE%\.devlogs`. |
| `./run.ps1 -Port 9000` | Use another local port |

Dev mode refuses to run on 8787, because `tailscale serve` exposes that port to your tailnet.

### 3. Your projects

Every sub-folder of `%USERPROFILE%\.devlogs` is a project, and hxgo itself is one of them. The Files panel lists them all. The Git panel lists those that are git repos. **New project** in the Files panel creates a folder, with `git init` if you want it.

### 4. Open it on the phone

1. Turn Tailscale on on the phone.
2. Open the URL `run.ps1` printed, `https://<pc-name>.<tailnet>.ts.net`, in Safari.
3. Tap **Share > Add to Home Screen > Add**.
4. Launch hxgo from the home screen. It opens full screen on the cat rose splash, then shows the editor right where you left it.

To find the URL later, look up the PC in the Tailscale app, or run `(tailscale status --json | ConvertFrom-Json).Self.DNSName` on the PC.

hxgo opens only on phones. A tablet or desktop browser gets a "hxgo runs on a phone" notice and never connects, so it can't take the session from your phone. During development, add `?anysize` to the URL to skip the check.

#### One device at a time

Only one phone drives hxgo at a time. If you open it on a second device, that device shows **hxgo is open on another device**. Tap **use it here** to take over. The first device then shows **hxgo moved to another device**. Your buffers, terminals and panels stay on the PC and carry over unchanged. If a device closes hxgo, the PC frees its slot after 30 seconds.

### 5. Language servers

The editor starts a language server when you open a file in that language, if the server is installed. Without one, the file still opens with highlighting. Install any of these on the PC, then restart hxgo:

| Language | Server | Install (pwsh) |
|---|---|---|
| Rust | rust-analyzer | `rustup component add rust-analyzer` |
| TypeScript, JavaScript, TSX, JSX | TypeScript 7 (`tsc --lsp`) or typescript-language-server | `npm i -g typescript`, or `npm i -g typescript-language-server typescript@5` |
| HTML, CSS, SCSS, JSON | vscode-langservers-extracted | `npm i -g vscode-langservers-extracted` |
| Python | pyright (preferred), basedpyright, pylsp or ruff | `npm i -g pyright` |
| Zig | zls | `winget install zigtools.zls` (needs a matching `zig` on PATH) |
| Markdown | marksman | `winget install Artempyanykh.Marksman` |

If ruff is installed, it adds lint diagnostics for Python. npm servers are started through their `.cmd` shims, so a global `npm i -g` is all they need.

Each server runs from the topmost folder in the project that has a root marker (`Cargo.toml`, `package.json`, `pyproject.toml`, `build.zig` and so on), or else from the project folder.

### 6. Configuration

`run.ps1` sets the first five for you.

| Variable | Default | Meaning |
|---|---|---|
| `HXGO_ROOT` | `%USERPROFILE%\.devlogs` | The folder of projects |
| `HXGO_PORT` | `8787` (`8788` with `-Dev`) | Local port, loopback only |
| `HXGO_RUNTIME` | `server\runtime` | Grammars and queries |
| `HXGO_WEB` | `web\dist` | The built web app |
| `HXGO_DEV` | `0` | `1` skips the Tailscale identity check. Not allowed on 8787. |
| `HXGO_HOSTS` | (unset) | Extra hostnames hxgo answers to, comma-separated, such as a Tailscale IP or a short machine name |
| `HXGO_ALLOW` | (unset) | Tailscale logins allowed in, comma-separated. Unset means anyone on your tailnet. |
| `HXGO_DATA` | `%LOCALAPPDATA%\hxgo` | Where the editor session, terminals and UI state are saved |
| `HXGO_OPENCODE` | (search) | Path to `opencode`. Otherwise it's looked up on PATH, then in `~/.bun/bin` and `~/.opencode/bin`. |
| `HXGO_SHELL` | `pwsh.exe` | Shell for terminals |
| `RUST_LOG` | `info` | Server log level |

To open hxgo by its Tailscale IP or another name as well:

```powershell
$env:HXGO_HOSTS = '100.101.102.103,obsidian'; ./run.ps1
```

### 7. Security

- The server binds to `127.0.0.1` only. Nothing on your LAN can reach it.
- `tailscale serve` provides HTTPS and adds `Tailscale-User-Login` to each request. hxgo refuses requests without it. Use `HXGO_ALLOW` to limit access to your own login if you share the tailnet.
- **Host check:** hxgo answers only to this PC's `*.ts.net` name, `localhost`, `127.0.0.1` and anything in `HXGO_HOSTS`. This blocks DNS rebinding.
- **Origin guard:** API calls need the `X-Hxgo: 1` header and a same-origin `Origin` header. WebSockets need a matching `Origin`, and cross-site requests are refused. Other web pages open in your browser can't drive hxgo.
- **Don't use `tailscale funnel`** for hxgo. It would put a shell on your PC on the public internet.
- Deleting a file from the Files panel moves it to `.hxgo-trash/` in that project. Nothing is hard-deleted.

### 8. Tests

Unit tests, from `server/`:

```powershell
cargo test -p hxgo-common -p hxgo-services          # includes a real pwsh-under-ConPTY test and a git test
$env:HXGO_TEST_RUNTIME = "$PWD\runtime"; cargo test -p hxgo-editor
```

The end-to-end suite runs with Playwright against a real `hxgo.exe` on port 8799, with throwaway fixture projects and its own `HXGO_DATA`, so your session is never touched. Build first with `./run.ps1 -Dev`, then stop it.

```powershell
cd tests/e2e
npm ci
npx playwright install webkit
npx playwright test                       # everything
npx playwright test --project=protocol    # server only, no browser
npx playwright test --project=iphone-15   # one phone size (also iphone-se, iphone-15-pro-max)
npx playwright show-report
```

Set `HXGO_E2E_AGENT=1` to also test the opencode agent. [tests/e2e/README.md](../tests/e2e/README.md) has every option.

#### Working on the UI without the server

```powershell
cd web
npm run build; npm run mock     # canned server on http://127.0.0.1:8788
npm run dev                     # or Vite with hot reload, proxying to the mock
npm run shots                   # screenshots of every screen into web/shots
```

`LAG=600 npm run mock` adds latency so you can watch the local typing echo.

### 9. Troubleshooting

| Symptom | Fix |
|---|---|
| `401 open hxgo through tailscale serve` | You reached the port directly. Use the `https://…ts.net` URL, or `-Dev` on the PC. |
| `403 not allowed` | Your login isn't in `HXGO_ALLOW`. |
| `403` with a host or origin error | You opened hxgo by an IP or name it doesn't know. Add it to `HXGO_HOSTS`. |
| `401` even through the ts.net URL | Tailscale sends identity headers only for normal user devices. Tagged devices and devices shared in from another tailnet don't get them. |
| Phone can't load the URL | Check that Tailscale is on in the phone, MagicDNS and HTTPS are on, and `tailscale serve status` shows `proxy http://127.0.0.1:8787`. |
| `Port 8787 is already used by …` | Another program holds the port. Stop it, or pass `-Port`. |
| "hxgo runs on a phone" | You opened it on a tablet or desktop. Use a phone, or add `?anysize` while developing. |
| "hxgo is open on another device" | Tap **use it here**. |
| The splash says server not reachable | hxgo isn't running or Tailscale is off. Start `./run.ps1` and tap **retry**. |
| A spinning counter in the status line | Edits are waiting for the PC. They're saved on the phone and are sent when it reconnects. |
| No colours for a file | Its grammar isn't built. Run `./run.ps1 -Grammars`. |
| "no language server installed for …" | Install one from [section 5](#5-language-servers) and restart hxgo. |
| Agent says offline | Install opencode, or set `HXGO_OPENCODE`, then tap the restart button in the Agent header. |
| Old version after an update | Swipe the home screen app away and reopen it. |
