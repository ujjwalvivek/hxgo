# Setting up hxgo

This guide takes you from a fresh Windows PC to hxgo on your phone's home screen.

## 1. Prerequisites (on the PC)

| Tool | Why | Check |
|---|---|---|
| Windows 10 or 11 | ConPTY for the terminal | |
| [PowerShell 7](https://aka.ms/powershell) (`pwsh`) | `run.ps1` uses pwsh 7 syntax, and terminals run pwsh | `pwsh -v` |
| [Rust](https://rustup.rs) with the MSVC toolchain | builds the server | `cargo -V` |
| Visual Studio Build Tools, "Desktop development with C++" | the MSVC linker, plus the C compiler for tree-sitter grammars | `where cl` from a dev prompt |
| [Node.js](https://nodejs.org) 20.19+ or 22.12+ | builds the web app (Vite 7) | `node -v` |
| [Git](https://git-scm.com) | pulls `helix-core`, grammar sources and powers the Git panel | `git --version` |
| [Tailscale](https://tailscale.com/download) | the only way the phone reaches hxgo | `tailscale status` |
| [opencode](https://opencode.ai) *(optional)* | the Agent panel | `opencode --version` |

On the phone you need Tailscale installed and signed in to the **same tailnet** as the PC, and Safari.

### Tailnet settings

`tailscale serve` needs HTTPS certificates, which need two switches on in the [Tailscale admin console](https://login.tailscale.com/admin/dns):

1. **MagicDNS** on.
2. **HTTPS Certificates** on.

## 2. Build and run

```powershell
cd C:\Users\Vivi\.devlogs\hxgo
./run.ps1
```

`run.ps1` does these steps, skipping what's already done:

1. **Web:** `npm ci` (first run only) and `npm run build` in `web/`, which produces `web/dist`.
2. **Grammars:** builds tree-sitter grammars into `server/runtime/grammars/` the first time, or when you pass `-Grammars`. They're compiled from source with the C compiler, so the first run takes a few minutes. The default set covers Rust, TOML, JS/TS/TSX, JSON, Python, Go, HTML, CSS, Markdown, Bash, PowerShell, YAML, C, Svelte and SQL.
3. **Server:** `cargo build --release --bin hxgo`. The first build fetches `helix-core` from the `ujjwalvivek/helide-rs` fork and takes a while.
4. **Tailscale:** if `tailscale serve` isn't already proxying to the server, runs `tailscale serve --bg --https=443 http://127.0.0.1:8787`, then prints the phone URL.
5. **Start:** sets the environment and runs `server\target\release\hxgo.exe`. It listens only on `127.0.0.1:8787`.

### Options

| Command | Does |
|---|---|
| `./run.ps1` | Build what changed and start |
| `./run.ps1 -SkipBuild` | Just start |
| `./run.ps1 -Grammars` | Force a grammar rebuild |
| `./run.ps1 -Dev` | Skip Tailscale and the identity check. Open `http://127.0.0.1:8787` in a desktop browser. |
| `./run.ps1 -Root D:\code` | Use another projects folder (default `%USERPROFILE%\.devlogs`) |
| `./run.ps1 -Port 9000` | Use another local port |

Leave the window open. Closing it stops hxgo. `tailscale serve --bg` keeps its setting across reboots, so you only need to rerun `run.ps1`.

## 3. Open it on the phone

1. Make sure Tailscale is connected on the phone.
2. Open the URL `run.ps1` printed, `https://<pc-name>.<tailnet>.ts.net`, in **Safari**.
3. Tap **Share → Add to Home Screen → Add**.
4. Launch hxgo from the home screen icon. It opens full screen, with no Safari bars, to a blank editor.

To find the URL later: `tailscale status --json | ConvertFrom-Json | % { $_.Self.DNSName }`, or check the Tailscale app.

On Android, open the URL in Chrome and choose **Install app** or **Add to Home screen**. hxgo is tuned for iOS, but nothing in it is iOS-only.

## 4. Configuration

`run.ps1` sets these for you. Set them yourself only if you start `hxgo.exe` directly.

| Variable | Default | Meaning |
|---|---|---|
| `HXGO_ROOT` | `%USERPROFILE%\.devlogs` | Folder with one sub-folder per project. Each git repo in it shows up in the Git panel's repo picker (`/api/repos`). Since hxgo lives in `.devlogs` too, it is one of the projects. |
| `HXGO_PORT` | `8787` | Local port (loopback only) |
| `HXGO_RUNTIME` | `server\runtime` | Helix runtime: `queries/` and `grammars/` |
| `HXGO_WEB` | `web\dist` | Built web app |
| `HXGO_DEV` | `0` | `1` skips the Tailscale identity check |
| `HXGO_ALLOW` | *(unset)* | Comma-separated Tailscale logins allowed in, e.g. `you@example.com`. Unset means anyone on your tailnet. |
| `HXGO_OPENCODE_PORT` | `4096` | Port for the `opencode serve` child process |
| `RUST_LOG` | `info` | Server log level |

## 5. Security

- The server binds to `127.0.0.1` only. Nothing on your LAN can reach it.
- `tailscale serve` adds identity headers (`Tailscale-User-Login`, `Tailscale-User-Name`) to every request from the tailnet. hxgo refuses any request without them, with `401 open hxgo through tailscale serve`.
- Set `HXGO_ALLOW` to your own login if other people share your tailnet.
- **Never use `tailscale funnel`** for hxgo. It would put a shell on your PC on the public internet.
- Deleting a file from the Files panel moves it to `.hxgo-trash/` in the project rather than erasing it.

## 6. Troubleshooting

| Symptom | Fix |
|---|---|
| `401 open hxgo through tailscale serve` | You reached the port directly. Use the `https://…ts.net` URL, or run with `-Dev` for a desktop browser on the PC. |
| `403 not allowed` | Your login isn't in `HXGO_ALLOW`. |
| `401` from the phone even through the ts.net URL | Identity headers are only sent for normal user devices. Tagged devices and devices shared in from another tailnet don't get them. |
| Phone can't load the URL at all | Check Tailscale is on in the phone, MagicDNS and HTTPS are on, and `tailscale serve status` shows `proxy http://127.0.0.1:8787`. |
| `tailscale not found` warning | Install Tailscale, or add it to `PATH`, and rerun. |
| Grammar build fails | Install the Visual Studio Build Tools C++ workload, then `./run.ps1 -Grammars`. |
| No syntax colours for a file | Its grammar isn't in the default set, or the build was skipped. Rerun with `-Grammars`. |
| Agent panel errors | Install opencode and check `opencode serve` runs by hand. hxgo starts it on first use. |
| Old version after an update | Close the home screen app fully (swipe it away) and reopen it. |
| Screen looks frozen after the phone slept | hxgo reconnects on its own, and the editor state lives on the PC so nothing is lost. If it stays stuck, close and reopen the app. *(Reconnect polish is planned for phase 4.)* |

## 7. Development

- `cd web; npm run dev` runs Vite with hot reload and proxies sockets to the server on `:8787`. Run the server with `./run.ps1 -Dev -SkipBuild` beside it.
- Each crate under `server/` builds and tests on its own, e.g. `cargo test -p hxgo-editor`.
- The protocol is in [`PROTOCOL.md`](../PROTOCOL.md). Change it there first.
