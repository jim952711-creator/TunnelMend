# TunnelMend command-line scripts for Windows

[Simplified Chinese](README.zh-CN.md) · [Desktop guide](../../README.md)

This optional setup uses upstream FortiRustVPN and system certificate trust. On an authorized Windows x64 device, quit the desktop app before proceeding.

1. Review and run `install.bat` with administrator privileges. The setup needs Git, Rust and internet access. It builds the client, downloads Wintun and registers `TunnelMendCLI` as a SYSTEM task that runs at login.
2. Edit `C:\ProgramData\tunnelmend\config.toml` locally. Replace the example gateway, port, username and password. Keep `insecure = false`. This upstream client does not use the desktop app's `trusted_cert` field.
3. Run `start.bat`, `status.bat` and `stop.bat` in the installation directory. Keep profiles, status output and logs private.

Running `C:\ProgramData\tunnelmend\uninstall.ps1` in an elevated PowerShell session removes the task, local settings and logs.
