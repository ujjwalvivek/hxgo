# hxgo

A phone-first, Helix-style code editor: helide-web's counterpart for the phone. It runs on a Linux server next to your code and opens on your iPhone over Tailscale. It includes files, fuzzy search, git, persistent fish terminals, and the opencode and claude agents. `hxgo-linux-x86_64` is a single file: the web app and the syntax grammars are built in.

## What's new in 0.3.0
- hxgo moved from a Windows PC to the home server, next to helide-web, over the same code folder. The Windows scripts (run.ps1, the autostart tools, grammars.ps1) and the Windows exe build are gone; releases are a Linux binary now.
- New look: paper, helide-web's theme, is the default, with helide's mark as the icon and an HXGO wordmark. The original rose theme stays: "toggle theme" in the quick switcher.
- Terminals run fish. Command blocks, exit codes, the folder and `file:line` taps work as they did with pwsh. Auto-pairing plugins are switched off in hxgo's shells, since the phone sends a whole command line at once.
- The agent tab runs claude as well as opencode. Tap the name in its header to switch; each keeps its own session.
- Go joins the languages with a language server (gopls).
- `:w` refuses to overwrite a file another editor saved since you opened it (`:w!` keeps yours, `:reload` takes theirs), now with a test.
- Fixed: a Svelte error when a focused field disappeared (state changed during teardown).
- Saved state has one home on Linux, `~/.local/share/hxgo` (or `HXGO_DATA`); before, the editor session and the terminals fell back to two different folders.
- helix-core and the grammars follow helide-rs 4b6f933.

## What's new in 0.2.4
- A bottom band with the hxgo wordmark sits under every view (editor, terminal, agent, files and git). Keys and panels stop above it, so the home-indicator swipe never lands on a key and the first tap on the terminal and agent keys works. The band hides while the keyboard is up.
- Agent: the typing caret stays at the end of what you typed, so a tap can't strand it mid-text. New keys: `clr` clears the prompt line, `home` and `end` move to its ends.
- Agent and terminal no longer jump when the keyboard opens: the screen keeps its size and slides up so the prompt stays in view, instead of the program re-laying itself out.
- Terminal: each command block keeps its own output once it finishes, so `clear`, redraws and long sessions no longer show "(scrolled out of history)" or another command's output under it. `clear` / `cls` start the block list over. Block text is as wide as the shell, so box tables (sccc, etc.) stay whole, and the last lines are no longer cut off.

## What's new in 0.2.3
- Agent: type straight into opencode's own prompt with autocorrect, predictions and dictation; long-press the prompt for the iOS Paste menu.
- Agent: taps click inside opencode (tabs, buttons, list items). Swipes still scroll. Turn on `sel` and drag to select, then `copy`; `paste` pastes the clipboard.
- Editor: `y` also copies to the phone's clipboard. Paste from the clipboard with the `paste` key in insert mode or "paste from clipboard" in the space menu.
- Terminal: a `paste` key; long-press command output to select and copy it.

## What's new in 0.2.2
- Agent: the opencode screen repaints itself once a scroll settles, so stale letters no longer pile up down the left edge. Tap the size readout (e.g. 61x43) in the header to repaint by hand.
- Terminals measure character widths with Unicode 11 tables, so emoji and wide symbols no longer push a row out of line.

## What's new in 0.2.1
- iPhone home-screen app: the status bar is now opaque in the app's colour, so the app fills the screen down to the bottom edge and the top bar is no longer blurred (iOS 26). Remove the hxgo icon from the Home Screen and add it again from Safari to pick this up.

## What's new in 0.2.0
- iPhone home-screen app fills the screen again: no blank band at the bottom, top bar clear of the status bar after the keyboard closes (works around the iOS 26 viewport bug).
- Drag the editor to scroll, with a flick to keep it going. The view stays put until the cursor moves.
- Agent: opencode reconnects to a clean, redrawn screen, and a hxgo restart no longer replays its old output with repeated "hxgo restarted" lines.
- Terminal: `ls` / `dir` use a narrow table so names don't wrap a letter at a time; short output shows in full instead of folding to the last two lines.

## Run it
1. Install [Tailscale](https://tailscale.com/download) on the server and the phone, same tailnet, with MagicDNS and HTTPS certificates on.
2. Download `hxgo-linux-x86_64` to the server, make it executable, and start it with your code folder (each sub-folder is a project):
   ```
   chmod +x hxgo-linux-x86_64
   HXGO_ROOT=~/code ./hxgo-linux-x86_64
   tailscale serve --bg --https=8446 http://127.0.0.1:8787   # once; it persists
   ```
3. On the iPhone, open `https://<server>.<tailnet>.ts.net:8446` in Safari, then Share → Add to Home Screen.

It needs glibc 2.39 or newer. Optional: fish (the terminal shell, or set `HXGO_SHELL`), opencode and claude for the agent tab, and language servers (rust-analyzer, typescript-language-server, pyright, gopls, marksman...) on PATH.

Settings (environment variables, all optional):
- `HXGO_ROOT`: projects folder (default `~/.devlogs`)
- `HXGO_PORT`: default 8787
- `HXGO_DATA`: saved session, terminals and UI state (default `~/.local/share/hxgo`)
- `HXGO_HOSTS`: extra hostnames or the Tailscale IP to answer to (default: the `*.ts.net` name and localhost)
- `HXGO_ALLOW`: Tailscale logins allowed in (default: anyone on the tailnet)

The built-in grammars unpack to `~/.cache/hxgo` on first start. To keep it running, use a systemd user service; the repo's `deploy/hxgo.service` and `deploy/run.sh` are the ones the author runs.
