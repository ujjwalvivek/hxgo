#!/usr/bin/env bash
# Started by hxgo.service on datacenter. hxgo listens on 127.0.0.1 only; tailscale serve puts it
# on https://datacenter.<tailnet>.ts.net:8446 and adds the identity header hxgo requires.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
# The same code folder as helide-web: every GitHub repo, kept fresh by sourcecode-sync.
export HXGO_ROOT="${HXGO_ROOT:-/mnt/datapool/4/sourcecode}"
export HXGO_PORT="${HXGO_PORT:-8787}"
export HXGO_WEB="$here/web"
export HXGO_RUNTIME="$here/runtime"
export HXGO_DATA="${HXGO_DATA:-$HOME/.local/share/hxgo}"
export COLORTERM=truecolor
# At boot this service starts before the desktop login gives the user manager its PATH, so the
# agents (claude, opencode), fish and the language servers would see only /usr/bin.
login_path="$(bash -lc 'printf %s "$PATH"' 2>/dev/null)" && [ -n "$login_path" ] && export PATH="$login_path"
# The user manager carries datacenter's desktop session; programs in hxgo's terminals must not
# reach for the Plasma clipboard or open windows there.
unset DISPLAY WAYLAND_DISPLAY
mkdir -p "$HXGO_DATA"
exec "$here/hxgo"
