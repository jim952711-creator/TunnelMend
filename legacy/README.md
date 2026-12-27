# TunnelMend command-line scripts

[简体中文](#简体中文) · [Desktop guide](../README.md)

These optional scripts connect at startup or login. Desktop users can skip them. Run only one client at a time and keep profiles and logs private.

## macOS setup

Install openfortivpn and prepare a local profile from the repository root. If a profile already exists, review it before making changes.

```sh
mkdir -p "$HOME/.config/tunnelmend"
cp -n examples/macos.conf.example "$HOME/.config/tunnelmend/config"
chmod 600 "$HOME/.config/tunnelmend/config"
```

Replace the placeholders locally and verify the certificate fingerprint with your administrator. Run `zsh legacy/macos/install.sh` to copy the profile into the protected `/Library/Application Support/TunnelMend CLI` directory and start the boot service `local.tunnelmend.cli.reconnect`. Rerun the installer after changing your profile.

From `legacy/macos/`, use `zsh status.sh`, `zsh stop.sh` or `zsh start.sh`. Stopping does not disable startup at the next boot. To remove the service, stop it first and have an administrator remove its launch daemon plist and service directory.

## Windows setup

See the [Windows guide](windows/README.md). These scripts use the upstream client with a different configuration format from the desktop app.

---

## 简体中文

这里保留两个平台的独立脚本方案，供需要开机或登录自动连接的用户参考。**桌面版用户无需安装**。两种方式不要同时运行。配置和日志均可能含有敏感信息。

## macOS

安装 openfortivpn 后，在仓库根目录执行以下命令。若本地已有配置，请直接检查原文件，避免覆盖。

```sh
mkdir -p "$HOME/.config/tunnelmend"
cp -n examples/macos.conf.example "$HOME/.config/tunnelmend/config"
chmod 600 "$HOME/.config/tunnelmend/config"
```

在本机编辑该文件并替换所有演示值。核实管理员提供的证书指纹，再运行 `zsh legacy/macos/install.sh`。安装器会复制配置到受限的 `/Library/Application Support/TunnelMend CLI`，注册开机运行的 `local.tunnelmend.cli.reconnect` 并立即启动。更换配置后需再次运行安装器。

在 `legacy/macos/` 下执行 `zsh status.sh`、`zsh stop.sh` 或 `zsh start.sh`。停止只影响本次运行。永久移除时先停止，再由管理员移除 `/Library/LaunchDaemons/local.tunnelmend.cli.reconnect.plist` 和上述服务目录，按需清理用户配置及日志。

## Windows

参阅 [Windows 脚本版安装说明](windows/README.md)。此方案使用上游客户端，配置格式与桌面版有差异。
