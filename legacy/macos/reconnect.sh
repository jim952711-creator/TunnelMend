#!/bin/zsh
# VPN 自动重连守护脚本（launchd 以 root 运行时可不写 sudo）
umask 077
export PATH=/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:/usr/local/bin

VPN_DIR="$(cd "$(dirname "$0")" && pwd)"
CONFIG="$VPN_DIR/config"
# root（LaunchDaemon）写系统日志；当前用户写目录下日志，避免被 root 创建后无法追加
if [ "$(id -u)" -eq 0 ]; then
  LOG="/Library/Logs/tunnelmend-reconnect.log"
else
  LOG="$VPN_DIR/vpn.user.log"
fi
OFVPN="$(command -v openfortivpn 2>/dev/null || true)"
if [ -z "$OFVPN" ]; then
  if [ -x "/opt/homebrew/bin/openfortivpn" ]; then
    OFVPN="/opt/homebrew/bin/openfortivpn"
  else
    echo "openfortivpn not found. Please install it first." >&2
    exit 127
  fi
fi

log() {
  echo "[$(date '+%Y-%m-%d %H:%M:%S')] $1" | tee -a "$LOG"
}

log "=== VPN reconnect daemon started (uid=$(id -u)) ==="

if [ ! -f "$CONFIG" ]; then
  log "config not found: $CONFIG"
  exit 1
fi

while true; do
  log "Connecting..."
  if [ "$(id -u)" -eq 0 ]; then
    "$OFVPN" -c "$CONFIG" </dev/null >> "$LOG" 2>&1
  else
    # Retry without a terminal prompt, including when the sudo timestamp expires.
    sudo -n "$OFVPN" -c "$CONFIG" </dev/null >> "$LOG" 2>&1
  fi
  EXIT=$?
  log "VPN exited (code=$EXIT), retrying in 5s..."
  sleep 5
done
