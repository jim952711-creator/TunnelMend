#!/bin/zsh
# Install the optional auto-start service only after the user prepares a local profile.
set -eu
SOURCE_DIR="$(cd "$(dirname "$0")" && pwd)"
CONFIG_FILE="$HOME/.config/tunnelmend/config"
VPN_DIR="/Library/Application Support/TunnelMend CLI"
PLIST_FILE="/Library/LaunchDaemons/local.tunnelmend.cli.reconnect.plist"
if [[ ! -f "$CONFIG_FILE" ]] || grep -Eq 'vpn\.example\.org|YOUR_PASSWORD_HERE|^trusted-cert *= *0{64}$' "$CONFIG_FILE"; then
  echo "请先在本机配置 $CONFIG_FILE，替换网关、端口、账号、密码和证书指纹。"
  exit 1
fi
if [[ ! -x /opt/homebrew/bin/openfortivpn && ! -x /usr/local/bin/openfortivpn ]]; then
  echo "请先安装 openfortivpn。"
  exit 1
fi
chmod 600 "$CONFIG_FILE"
sudo install -d -o root -g wheel -m 700 "$VPN_DIR"
sudo install -o root -g wheel -m 700 "$SOURCE_DIR/reconnect.sh" "$VPN_DIR/reconnect.sh"
sudo install -o root -g wheel -m 600 "$CONFIG_FILE" "$VPN_DIR/config"
sudo tee "$PLIST_FILE" >/dev/null <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
  <key>Label</key><string>local.tunnelmend.cli.reconnect</string>
  <key>ProgramArguments</key><array>
    <string>/bin/zsh</string><string>$VPN_DIR/reconnect.sh</string>
  </array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
</dict></plist>
PLIST
sudo chown root:wheel "$PLIST_FILE"
sudo chmod 644 "$PLIST_FILE"
exec zsh "$SOURCE_DIR/start.sh"
