#!/bin/zsh
# Removing a managed endpoint client requires coordination with the administrator.
set -eu
app="/Applications/FortiClientUninstaller.app"
if [[ -d "$app" ]]; then
  open "$app"
else
  echo "未找到 FortiClient 官方卸载程序，请联系设备管理员。"
  exit 1
fi
