#!/bin/zsh
set -e
if sudo launchctl print system/local.tunnelmend.cli.reconnect >/dev/null 2>&1; then
  sudo launchctl bootout system/local.tunnelmend.cli.reconnect
fi
echo "自动重连服务已停止，本次操作不会取消下次开机启动。"
