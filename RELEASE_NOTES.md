# hxgo

A phone-first, Helix-style code editor that runs on your Windows PC and opens on your iPhone over Tailscale. It includes files, fuzzy search, git, persistent pwsh terminals and opencode. `hxgo.exe` is a single file: the web app and the syntax grammars are built in.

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

## Prerequisites (on the PC)
- Windows 10/11, [PowerShell 7](https://aka.ms/powershell), [Git](https://git-scm.com)
- [Tailscale](https://tailscale.com/download) on the PC and the phone, same tailnet, with MagicDNS and HTTPS certificates turned on in the admin console
- Optional: [opencode](https://opencode.ai) for the Agent tab, and language servers (rust-analyzer, typescript-language-server, pyright, marksman...) on PATH

## Run it
1. Download `hxgo.exe` to e.g. `C:\Users\<you>\hxgo\`.
2. In pwsh:
   ```powershell
   tailscale serve --bg --https=443 http://127.0.0.1:8787   # once; it persists
   C:\Users\<you>\hxgo\hxgo.exe
   ```
3. On the iPhone, open `https://<pc-name>.<tailnet>.ts.net` in Safari, then Share → Add to Home Screen.

Settings (environment variables, all optional):
- `HXGO_ROOT`: projects folder (default `%USERPROFILE%\.devlogs`; each subfolder is a project)
- `HXGO_HOSTS`: extra hostnames or the Tailscale IP to answer to (default: the `*.ts.net` name and localhost)
- `HXGO_PORT`: default 8787

## Start at logon
Put `install-autostart.ps1` and `uninstall-autostart.ps1` next to a repo checkout's `tools/` folder, or register the exe directly:
```powershell
$exe = "$HOME\hxgo\hxgo.exe"
$a = New-ScheduledTaskAction -Execute $exe -WorkingDirectory (Split-Path $exe)
$t = New-ScheduledTaskTrigger -AtLogOn -User "$env:USERDOMAIN\$env:USERNAME"
$s = New-ScheduledTaskSettingsSet -ExecutionTimeLimit 0 -RestartCount 999 -RestartInterval (New-TimeSpan -Minutes 1) -AllowStartIfOnBatteries
Register-ScheduledTask hxgo -Action $a -Trigger $t -Settings $s -Force; Start-ScheduledTask hxgo
```
Remove it with `Unregister-ScheduledTask hxgo -Confirm:$false; Stop-Process -Name hxgo`.

## Logs and data
Started from a terminal, logs go to that terminal. Saved terminals, UI state and the unpacked runtime are in `%LOCALAPPDATA%\hxgo`.

## Update
Stop hxgo (`Stop-ScheduledTask hxgo` or Ctrl+C), replace `hxgo.exe`, then start it again.

## Uninstall
Remove the scheduled task (above), run `tailscale serve reset`, then delete `hxgo.exe` and `%LOCALAPPDATA%\hxgo`.
