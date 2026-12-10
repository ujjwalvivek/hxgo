#!/usr/bin/env bash
# Build hxgo on marchy and put it on datacenter: ~/Homelab/hxgo, user service hxgo,
# tailscale serve on :8446. Run from anywhere: deploy/deploy.sh [--grammars]
# The binary is built here (marchy's glibc is newer, but hxgo only needs 2.39; datacenter has 2.43).
set -euo pipefail
repo="$(cd "$(dirname "$0")/.." && pwd)"
host="${HXGO_HOST:-datacenter}"
target="${CARGO_TARGET_DIR:-$repo/server/target}"
runtime="$repo/server/runtime"

cd "$repo/web"
[ -d node_modules ] || npm ci --no-audit --no-fund
npm run build

cd "$repo/server"
CARGO_TARGET_DIR="$target" cargo build --release -p hxgo
if [ "${1:-}" = "--grammars" ] || [ ! -d "$runtime/grammars" ]; then
  CARGO_TARGET_DIR="$target" cargo run --release -p hxgo-editor --bin hxgo-grammars -- "$runtime"
fi

ssh "$host" 'mkdir -p ~/Homelab/hxgo/runtime ~/Homelab/hxgo/web ~/.config/systemd/user'
# under a temp name, then mv: a running binary can't be overwritten in place
scp -q "$target/release/hxgo" "$host:Homelab/hxgo/hxgo.new"
scp -q "$repo/deploy/run.sh" "$host:Homelab/hxgo/run.sh"
scp -q "$repo/deploy/hxgo.service" "$host:.config/systemd/user/hxgo.service"
rsync -a --delete "$repo/web/dist/" "$host:Homelab/hxgo/web/"
rsync -a --delete --exclude sources "$runtime/" "$host:Homelab/hxgo/runtime/"
ssh "$host" bash -s <<'EOF'
set -e
cd ~/Homelab/hxgo && mv hxgo.new hxgo
cp ~/.config/systemd/user/hxgo.service ~/Homelab/units/hxgo.service
systemctl --user daemon-reload
systemctl --user enable hxgo.service >/dev/null 2>&1
systemctl --user restart hxgo.service
tailscale serve status 2>/dev/null | grep -q ':8446' || tailscale serve --bg --https=8446 http://127.0.0.1:8787
sleep 2
systemctl --user is-active hxgo.service
EOF
echo "hxgo: https://datacenter.tail1db465.ts.net:8446 (http://hxgo.home)"
