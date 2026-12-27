#!/bin/zsh
if sudo launchctl print system/local.tunnelmend.cli.reconnect 2>/dev/null | grep -E '^\s*(state|pid) ='; then
  echo "自动重连服务已加载。"
else
  echo "未检测到自动重连服务。"
fi
