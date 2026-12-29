# TunnelMend 桌面版

[English](README.md)

[返回安装与配置指南](../README.zh-CN.md)

Rust 和 egui 实现中文界面。`src/profile.rs` 负责读写本地配置，`src/diagnostics.rs` 将识别出的错误映射成摘要。配置文件独立于旧版脚本。构建不需要 VPN 账号或真实网关。

## 构建 v0.1.3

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

## 流量看板

进入「流量看板」，点击曲线右上角的时间范围。可选最近 1、5、15、30 分钟，1、3、6、12、24 小时，或 7、30 天。按具体时间查询时，请用 `YYYY-MM-DD HH:mm` 填写本地开始时间和结束时间，再点「应用筛选」。查询包含结束分钟，每次最多 30 天，也可以查更早的历史。

客户端约每 4 秒采样一次 VPN 网卡。时段用量按采样结束时间累计，峰值随筛选范围变化。断开时或查看自定义区间时显示平均速率，只统计有采样的时长。鼠标移至曲线可查看具体时刻的速率。断开、重连、重启应用都保留历史，缺少采样的时段留空。

从 0.1.2 开始，客户端在配置文件旁的 `traffic-v1` 目录按 UTC 日期保存 TSV 文件，记录时间戳、间隔毫秒数、下载和上传字节增量以及曲线断点标记。历史仅存本地，不自动过期。退出客户端后停止采样，Windows 卸载时会删除记录。

## 平台行为

macOS 版将新保存的 VPN 密码存入登录钥匙串。更换网关、端口、证书指纹或账号时需重新输入密码。只有手动连接时才会读取，拒绝访问会取消连接。授权组件通过本地套接字接收会话配置。使用逐次授权时，应用会创建权限为 `0600` 的临时文件，操作结束后移除。后台服务始终使用独立的受限会话文件重连，不访问钥匙串。

**macOS** 通过 launchd 按需启动 openfortivpn，检测 PPP 进程、网卡和地址。优先使用 PPP LCP 回显。网关不兼容时回退到本地检查。配置中的指纹作为 openfortivpn 的 `trusted-cert` 传入。可选的“始终允许”组件需要 Xcode 命令行工具。该组件在 macOS 登录项中显示为 **TunnelMend Helper**。升级后请在“连接配置”中重新授权。卸载前先断开并撤销授权。卸载应用后如不再使用，可手动删除本机的 `desktop.conf`。

**Windows** 使用按需计划任务 `TunnelMendDesktop`，通过 Wintun、PPP 回显和后台进度监控判断连接是否异常。登录和隧道建立都会核对配置中的网关、证书指纹和有效期。卸载前先通过托盘退出。卸载程序会删除桌面版配置和日志。

## 第三方组件

- [openfortivpn](https://github.com/adrienverge/openfortivpn) 由用户单独安装，DMG 不包含该程序。
- [FortiRustVPN 固定版本](https://github.com/radrichard/fortirustvpn/tree/d537d463bf2eb97f846ac9a79798be6ccb68512f) 采用 [MIT 许可](scripts/FortiRustVPN-LICENSE.txt)。[补丁](scripts/fortirustvpn.patch) 和配套模块调整 TLS 校验、隧道健康检测、停止信号及错误摘要。
- [Wintun 0.14.1](https://www.wintun.net/) 使用官方预编译 DLL。Windows 安装目录保留 FortiRustVPN 和 Wintun 的许可文件。
- Rust 依赖版本见 [Cargo.lock](Cargo.lock) 和 Windows 引擎补丁。各依赖适用自身的许可。
