# TunnelMend command-line scripts for Windows

[简体中文](#简体中文) · [Desktop guide](../../README.md)

This optional setup uses upstream FortiRustVPN and system certificate trust. On an authorized Windows x64 device, quit the desktop app before proceeding.

1. Review and run `install.bat` with administrator privileges. The setup needs Git, Rust and internet access. It builds the client, downloads Wintun and registers `TunnelMendCLI` as a SYSTEM task that runs at login.
2. Edit `C:\ProgramData\tunnelmend\config.toml` locally. Replace the example gateway, port, username and password. Keep `insecure = false`. This upstream client does not use the desktop app's `trusted_cert` field.
3. Run `start.bat`, `status.bat` and `stop.bat` in the installation directory. Keep profiles, status output and logs private.

Running `C:\ProgramData\tunnelmend\uninstall.ps1` in an elevated PowerShell session removes the task, local settings and logs.

---

## 简体中文

这是早期的命令行方案，使用上游 FortiRustVPN 和 Windows 系统证书信任。桌面版的安装和证书指纹配置请看[主说明](../../README.md)。

1. 在允许使用第三方客户端的 Windows x64 设备上，先退出桌面版。确认具备管理员权限，检查安装脚本。安装过程需要 Git、Rust 和网络访问。
2. 运行 `install.bat`。安装脚本会编译客户端、下载 Wintun 并创建登录时自动运行的 SYSTEM 计划任务 `TunnelMendCLI`。
3. 在本机以管理员身份编辑 `C:\ProgramData\tunnelmend\config.toml`，替换网关、端口、账号和密码。请保持 `insecure = false`。上游客户端不使用桌面版的 `trusted_cert` 字段。
4. 在安装目录运行 `start.bat`，用 `status.bat` 检查状态，用 `stop.bat` 停止。配置、日志和状态输出可能包含敏感信息，请勿公开。

卸载时在管理员 PowerShell 中执行 `C:\ProgramData\tunnelmend\uninstall.ps1`。这会删除计划任务和安装目录内的配置与日志。
