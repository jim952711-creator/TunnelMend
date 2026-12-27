#!/bin/zsh
# Start FortiVPN auto reconnect

set -e

PLIST_FILE="/Library/LaunchDaemons/local.tunnelmend.cli.reconnect.plist"

if [ ! -f "$PLIST_FILE" ]; then
  echo "Missing launchd plist: $PLIST_FILE"
  echo "Run setup.sh first."
  exit 1
fi

sudo launchctl bootout system/local.tunnelmend.cli.reconnect 2>/dev/null || true
sudo launchctl bootstrap system "$PLIST_FILE"
echo "VPN started."
