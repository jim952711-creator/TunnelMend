# TunnelMend desktop

[简体中文](#简体中文) · [Install and configure](../README.md)

The desktop app uses Rust and egui. Local profile handling lives in [profile.rs](src/profile.rs) and error summaries in [diagnostics.rs](src/diagnostics.rs). Building and testing require no VPN credentials.

## Build v0.1.1

On macOS, install Xcode Command Line Tools, stable Rust, Git, Python 3, uv and NSIS. From the repository root, run the following commands.

```sh
cd desktop
rustup target add aarch64-apple-darwin x86_64-apple-darwin x86_64-pc-windows-gnullvm
./scripts/compact.sh
./scripts/windows.sh
```

The build writes a universal DMG, an x64 Windows installer and SHA-256 checksums to `desktop/dist/`. The macOS script checks both architectures, verifies the ad hoc signature and mounts the image to compare the bundled app. Windows cross-compilation uses llvm-mingw from PATH or `.build/llvm/bin`, downloading a pinned toolchain if needed. The script patches a pinned FortiRustVPN revision and builds the installer with NSIS.

## Tests

Run these commands from `desktop/` after the Windows build has prepared the tunnel sources. Menu and launchd tests need an active macOS desktop session. The Windows worker test needs PowerShell 7, available via PATH or `PWSH`. The simulations use local stand-ins for a gateway and Windows Task Scheduler.

```sh
cargo test --release --locked
cargo clippy --release --locked --all-targets -- -D warnings
python3 scripts/test-service.py
python3 scripts/test-launchd.py
python3 scripts/test-mac-control.py
./scripts/test-reconnect.sh
./scripts/test-tunnel-health.sh
python3 scripts/test-windows-worker.py
```

## System integration

- **macOS** uses launchd and openfortivpn. The worker monitors the PPP process, interface and address, with LCP echo checks on compatible gateways. The optional persistent permission requires Xcode Command Line Tools. In macOS Login Items, look for **TunnelMend Helper**. Disconnect and revoke the permission before removing the app.
- **Windows** uses the on-demand `TunnelMendDesktop` task, Wintun and a worker progress timeout. Login and tunnel setup verify the configured certificate fingerprint and validity period. Quit from the tray before uninstalling. The uninstaller removes local app settings and logs.

## Third-party components

- [openfortivpn](https://github.com/adrienverge/openfortivpn) is installed separately on macOS.
- The [FortiRustVPN revision](https://github.com/radrichard/fortirustvpn/tree/d537d463bf2eb97f846ac9a79798be6ccb68512f) retains its [MIT license](scripts/FortiRustVPN-LICENSE.txt). The [patch](scripts/fortirustvpn.patch) and companion modules cover TLS checks, tunnel health, shutdown and error summaries.
- The Windows [installation script](scripts/install-wintun.ps1) downloads [Wintun 0.14.1](https://www.wintun.net/) and checks the archive hash before extracting the unmodified driver and license.
- See [Cargo.lock](Cargo.lock) and the engine patch for Rust dependencies. Each component retains its own license.

---

## 简体中文

[返回安装与配置指南](../README.md)

Rust 和 egui 实现中文界面。`src/profile.rs` 负责读写本地配置，`src/diagnostics.rs` 将识别出的错误映射成摘要。配置文件独立于旧版脚本。构建不需要 VPN 账号或真实网关。

## 构建 v0.1.1

在 macOS 上安装 Xcode 命令行工具、稳定版 Rust、Git、Python 3、uv 和 NSIS。从仓库根目录执行以下命令。

```sh
cd desktop
rustup target add aarch64-apple-darwin x86_64-apple-darwin x86_64-pc-windows-gnullvm
./scripts/compact.sh
./scripts/windows.sh
```

`dist/` 包含通用 DMG、Windows x64 安装程序和 SHA-256 清单。Mac 构建使用临时签名，并挂载镜像核对应用和架构。Windows 构建优先使用 PATH 或 `.build/llvm/bin` 中的 llvm-mingw，缺失时下载脚本指定的版本并校验。脚本会检出固定版本的 FortiRustVPN、应用补丁并用 NSIS 打包。安装时由 [PowerShell 脚本](scripts/install-wintun.ps1) 从官网获取 Wintun，校验整个压缩包的 SHA-256 后才解压 DLL 和许可文件。首次构建需要网络。

## 测试

以下命令均在 `desktop/` 下执行。先完成 Windows 构建以准备隧道测试所用的源文件。模拟测试不连接真实 VPN。

```sh
cargo test --release --locked
cargo clippy --release --locked --all-targets -- -D warnings
python3 scripts/test-service.py
python3 scripts/test-launchd.py
python3 scripts/test-mac-control.py
./scripts/test-reconnect.sh
./scripts/test-tunnel-health.sh
python3 scripts/test-windows-worker.py
```

菜单和 launchd 测试需要已登录的 Mac 图形会话。Windows 后台测试需要 PowerShell 7，可通过环境变量 `PWSH` 指定可执行文件。模拟结果不能替代 Windows 实机安装和授权网关的端到端测试。

## 平台行为

**macOS** 通过 launchd 按需启动 openfortivpn，检测 PPP 进程、网卡和地址。优先使用 PPP LCP 回显。网关不兼容时回退到本地检查。配置中的指纹作为 openfortivpn 的 `trusted-cert` 传入。可选的“始终允许”组件需要 Xcode 命令行工具。该组件在 macOS 登录项中显示为 **TunnelMend Helper**。升级后请在“连接配置”中重新授权。卸载前先断开并撤销授权。卸载应用后如不再使用，可手动删除本机的 `desktop.conf`。

**Windows** 使用按需计划任务 `TunnelMendDesktop`，通过 Wintun、PPP 回显和后台进度监控判断连接是否异常。登录和隧道建立都会核对配置中的网关、证书指纹和有效期。卸载前先通过托盘退出。卸载程序会删除桌面版配置和日志。

## 第三方组件

- [openfortivpn](https://github.com/adrienverge/openfortivpn) 由用户单独安装，DMG 不包含该程序。
- [FortiRustVPN 固定版本](https://github.com/radrichard/fortirustvpn/tree/d537d463bf2eb97f846ac9a79798be6ccb68512f) 采用 [MIT 许可](scripts/FortiRustVPN-LICENSE.txt)。[补丁](scripts/fortirustvpn.patch) 和配套模块调整 TLS 校验、隧道健康检测、停止信号及错误摘要。
- [Wintun 0.14.1](https://www.wintun.net/) 使用官方预编译 DLL。Windows 安装目录保留 FortiRustVPN 和 Wintun 的许可文件。
- Rust 依赖版本见 [Cargo.lock](Cargo.lock) 和 Windows 引擎补丁。各依赖适用自身的许可。
