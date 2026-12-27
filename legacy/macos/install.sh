#!/bin/zsh
# One-command installer for FortiClient SSL VPN

set -e

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
exec zsh "$SCRIPT_DIR/setup.sh" "$@"
