#!/bin/zsh
# One-command status summary for FortiVPN

set -e

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
exec zsh "$SCRIPT_DIR/vpn-status.sh" "$@"
