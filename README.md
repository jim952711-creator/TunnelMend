# TunnelMend

**A FortiGate SSL VPN desktop client for macOS and Windows.** TunnelMend checks whether your tunnel is still working and reconnects when it drops. The app interface is in Simplified Chinese.

[简体中文](#简体中文) · [Download v0.1.1](https://github.com/jim952711-creator/TunnelMend/releases/tag/v0.1.1) · [Build from source](desktop/README.md) · [Report an issue](https://github.com/jim952711-creator/TunnelMend/issues)

If TunnelMend helps you, please give the project a ⭐️ on GitHub!

## Why TunnelMend?

After a Wi-Fi change or a wake from sleep, a VPN process can still be running while the tunnel has stopped carrying traffic. If you've spent time waiting for FortiClient, reconnecting by hand or searching logs for a failed connection, TunnelMend puts those tasks in one place.

- **Check the tunnel.** See when the client is starting, waiting or connected. TunnelMend monitors the virtual interface, assigned IPv4 address and heartbeat responses where supported.
- **Recover from a drop.** During a session you start, the worker retries about five seconds after the client exits. Disconnecting or quitting stops retries.
- **Find the cause.** Use the menu bar or system tray to control the connection. Review recent events, error codes and troubleshooting suggestions in the app.

TunnelMend supports password-based FortiGate SSL VPN access. It uses [openfortivpn](https://github.com/adrienverge/openfortivpn) on macOS and a patched [FortiRustVPN](https://github.com/radrichard/fortirustvpn) with [Wintun](https://www.wintun.net/) on Windows. It does not import OpenVPN `.ovpn` files or provide a VPN server or account. Check with your administrator if your network requires SSO, interactive MFA, device compliance checks or a specific client.

## Download and install

| Platform | Installer | Requirements |
| --- | --- | --- |
| macOS 12 or later · Apple silicon and Intel | [Universal DMG](https://github.com/jim952711-creator/TunnelMend/releases/download/v0.1.1/TunnelMend-macOS-universal-0.1.1.dmg) | Install openfortivpn separately. The app is ad hoc signed and has not been notarized by Apple. |
| Windows 10 or 11 · x64 | [Windows installer v0.1.0](https://github.com/jim952711-creator/TunnelMend/releases/download/v0.1.1/TunnelMend-Windows-x64-Setup-0.1.0.exe) | Chinese fonts, OpenGL and internet access to download Wintun. The installer is unsigned. |

Both platforms require administrator approval. Before opening the installer, compare its SHA-256 hash with [SHA256SUMS.txt](https://github.com/jim952711-creator/TunnelMend/releases/download/v0.1.1/SHA256SUMS.txt).

**macOS** · Run this in the download directory, then open the DMG and drag TunnelMend into Applications. Install the client with `brew install openfortivpn` or click **安装组件** if Homebrew is available.

```sh
shasum -a 256 TunnelMend-macOS-universal-0.1.1.dmg
```

**Upgrading on macOS** · If you enabled **始终允许**, disconnect and quit TunnelMend before replacing the app. Open **连接配置** and select **重新授权**. The background item named `control` will be replaced by **TunnelMend Helper**.

**Windows** · Run this in PowerShell, then run the installer. It downloads Wintun 0.14.1 from the official site and verifies the archive before extracting the driver.

```powershell
Get-FileHash .\TunnelMend-Windows-x64-Setup-0.1.0.exe -Algorithm SHA256
```

## Connect for the first time

1. Ask your administrator for the gateway, port and SHA-256 server certificate fingerprint. Open **连接配置** (Connection settings).
2. Fill in the fields below. Changing the gateway, port or fingerprint clears the password field, so enter the password last.
3. Choose **保存配置** (Save), then **连接 VPN** (Connect). Once **已连接** appears, test an internal service you are authorized to use.
4. Closing the window leaves the session running. Use **断开连接** (Disconnect), **停止重连** (Stop retrying) or **断开 VPN 并退出** (Disconnect and quit) to stop it.

| Field | Example | What to enter |
| --- | --- | --- |
| 网关 · Gateway | `vpn.example.org` | Hostname or IPv4 address without a scheme, port or path |
| 端口 · Port | `443` | Port provided by your administrator |
| 证书指纹 · Fingerprint | 64 zeros in the examples | Verified SHA-256 fingerprint, 64 hexadecimal digits without colons |
| 用户名 · Username | `demo-user` | Your VPN username |
| 密码 · Password | `YOUR_PASSWORD_HERE` | Enter it only on your device |

The [macOS](examples/macos.conf.example) and [Windows](examples/windows.toml.example) examples are placeholders. If the certificate changes, stop retrying and verify the new fingerprint through a trusted channel. Stop repeated login attempts to avoid an account lockout.

## Privacy and feedback

TunnelMend stores the password **in plaintext** in a local file with restricted permissions. On macOS, `~/.config/tunnelmend/desktop.conf` is created with mode `0600`. On Windows, `C:\Program Files\TunnelMend\data\desktop.toml` is restricted to SYSTEM and administrators. Local administrators can read these files.

For [issues](https://github.com/jim952711-creator/TunnelMend/issues), include the OS, app version, sanitized error code and steps to reproduce. Remove organization names, internal addresses, credentials, certificates and tokens. Do not upload raw logs, profiles or unredacted screenshots.

**Developer** · Jim · [jim952711@gmail.com](mailto:jim952711@gmail.com)

[Desktop source and tests](desktop/README.md) · [Optional command-line scripts](legacy/README.md) · [Apache License 2.0](LICENSE) · [Third-party components](desktop/README.md#third-party-components)

## Disclaimer

TunnelMend is an independent project. It is not affiliated with, sponsored by or endorsed by Fortinet. Product names and trademarks belong to their respective owners. Use it only on networks you are authorized to access and in accordance with your organization's policies.

The software is provided as is under the [Apache License 2.0](LICENSE). Connection speed, uninterrupted service and access to individual internal sites are not guaranteed. VPN connections can change routes and DNS settings. Test in an approved environment before relying on the client for critical work.

---

## 简体中文

**TunnelMend 是一款适用于 macOS 和 Windows 的 FortiGate SSL VPN 中文桌面客户端。** 它会检查隧道状态，在连接异常中断后自动重试。

[下载 v0.1.1](https://github.com/jim952711-creator/TunnelMend/releases/tag/v0.1.1) · [源码与构建](desktop/README.md#简体中文) · [反馈问题](https://github.com/jim952711-creator/TunnelMend/issues)

如果这个项目对您有帮助，请给个 ⭐️ 支持一下！

### 为什么开发 TunnelMend？

使用 FortiClient 时，有时会遇到连接等待时间长、网络切换后掉线、电脑唤醒后进程还在但内网打不开等问题。反复登录、手动重连和查找日志会打断工作。TunnelMend 把这些操作集中在一个窗口里。

- **识别隧道异常。** 显示启动、等待和已连接状态，检查虚拟网卡、分配的 IPv4 地址，并在网关支持时结合心跳响应判断连接是否正常。
- **断线后自动重试。** 用户主动发起连接后，后台会在客户端退出约 5 秒后重试。手动断开或退出会停止重连。
- **快速排查问题。** 从菜单栏或系统托盘直接控制连接，在运行记录中查看近期事件、错误码和排查建议。

本项目适用于账号密码登录的 FortiGate SSL VPN。macOS 使用 [openfortivpn](https://github.com/adrienverge/openfortivpn)，Windows 使用带补丁的 [FortiRustVPN](https://github.com/radrichard/fortirustvpn) 和 [Wintun](https://www.wintun.net/)。本工具不支持 OpenVPN 的 `.ovpn` 文件，也不提供 VPN 服务器或账号。若组织要求单点登录、交互式多因素认证、终端合规检查或指定客户端，请先咨询管理员。

### 下载与安装

两个平台都需要管理员授权。下载后请用[上方命令](#download-and-install)计算安装包的 SHA-256，并与 [SHA256SUMS.txt](https://github.com/jim952711-creator/TunnelMend/releases/download/v0.1.1/SHA256SUMS.txt) 核对。

| 平台 | 下载 | 安装说明 |
| --- | --- | --- |
| macOS 12 及以上，Apple 芯片和 Intel | [通用 DMG](https://github.com/jim952711-creator/TunnelMend/releases/download/v0.1.1/TunnelMend-macOS-universal-0.1.1.dmg) | 将 TunnelMend 拖入“应用程序”。使用 `brew install openfortivpn` 安装客户端，或在已安装 Homebrew 时点击“安装组件”。应用采用临时签名，未经 Apple 公证。 |
| Windows 10 / 11 x64 | [安装程序 v0.1.0](https://github.com/jim952711-creator/TunnelMend/releases/download/v0.1.1/TunnelMend-Windows-x64-Setup-0.1.0.exe) | 需要中文字体和 OpenGL 支持。安装程序未做发布者签名，安装时会联网从官网下载 Wintun 0.14.1 并校验压缩包。 |

**macOS 升级提示** · 如果已开启“始终允许”，请先断开连接并退出 TunnelMend。替换应用后，打开“连接配置”，点击“重新授权”。后台项目中的 `control` 将更新为 **TunnelMend Helper**。

### 第一次连接

1. 向管理员取得网关、端口和服务器证书的 SHA-256 指纹，打开“连接配置”。
2. 参照下表填写。修改网关、端口或指纹会清空密码输入框，请最后输入密码。
3. 点击“保存配置”，再点“连接 VPN”。看到“已连接”后，访问一个获准使用的内网站点验证。
4. 关闭窗口会保留后台连接。要结束会话，请点“断开连接”“停止重连”或“断开 VPN 并退出”。

| 字段 | 演示值 | 填写规则 |
| --- | --- | --- |
| 网关 | `vpn.example.org` | 域名或 IPv4，不含协议、端口和路径 |
| 端口 | `443` | 使用管理员提供的端口 |
| 证书指纹 | 示例文件中的 64 个零 | 经核实的 64 位十六进制 SHA-256 指纹，去掉冒号 |
| 用户名 | `demo-user` | 自己的 VPN 账号 |
| 密码 | `YOUR_PASSWORD_HERE` | 仅在本机输入 |

[macOS 示例](examples/macos.conf.example)和 [Windows 示例](examples/windows.toml.example)仅用于演示格式，无法直接登录。证书变更时，请停止重试并通过可信渠道核实新指纹。反复认证失败时也应停止重连，以免触发账号锁定。

### 隐私与反馈

TunnelMend 将密码以**明文**保存在受权限保护的本机文件中。macOS 配置位于 `~/.config/tunnelmend/desktop.conf`，新建文件权限为 `0600`。Windows 默认位于 `C:\Program Files\TunnelMend\data\desktop.toml`，仅限 SYSTEM 和管理员访问。本机管理员仍可读取配置。

[反馈问题](https://github.com/jim952711-creator/TunnelMend/issues)时，请提供系统版本、应用版本、脱敏后的错误码和复现步骤。请移除组织名称、内网地址、凭据、证书和令牌，切勿上传原始日志、配置或未脱敏的截图。

**开发者** · Jim · [jim952711@gmail.com](mailto:jim952711@gmail.com)

[桌面版源码与测试](desktop/README.md#简体中文) · [可选命令行脚本](legacy/README.md#简体中文) · [Apache License 2.0](LICENSE) · [第三方组件](desktop/README.md#第三方组件)

### 免责声明

TunnelMend 是独立开源项目，与 Fortinet 无隶属关系，未获得其赞助或背书。产品名称和商标归各自权利人所有。请仅在获得授权的网络中使用，并遵守所在组织的管理规定。

本软件依据 [Apache License 2.0](LICENSE) 按现状提供，不保证连接速度、服务连续性或特定内网站点的可用性。VPN 连接可能改变路由和 DNS 设置，用于关键业务前请先在获准的环境中测试。
