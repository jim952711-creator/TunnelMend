# TunnelMend

[English](README.md)

**TunnelMend 是一款适用于 macOS 和 Windows 的 FortiGate SSL VPN 中文桌面客户端。** 它会检查隧道状态，在连接异常中断后自动重试。

[下载 v0.1.3](https://github.com/jim952711-creator/TunnelMend/releases/tag/v0.1.3) · [源码与构建](desktop/README.zh-CN.md) · [反馈问题](https://github.com/jim952711-creator/TunnelMend/issues)

如果这个项目对您有帮助，请给个 ⭐️ 支持一下！

## 为什么开发 TunnelMend？

使用 FortiClient 时，有时会遇到连接等待时间长、网络切换后掉线、电脑唤醒后进程还在但内网打不开等问题。反复登录、手动重连和查找日志会打断工作。TunnelMend 把这些操作集中在一个窗口里。

- **识别隧道异常。** 显示启动、等待和已连接状态，检查虚拟网卡、分配的 IPv4 地址，并在网关支持时结合心跳响应判断连接是否正常。
- **断线后自动重试。** 用户主动发起连接后，后台会在客户端退出约 5 秒后重试。手动断开或退出会停止重连。
- **查看流量。** 在[流量看板](#流量看板)中查看实时网速、峰值和选定时段的上传、下载总量。
- **快速排查问题。** 从菜单栏或系统托盘直接控制连接，在运行记录中查看近期事件、错误码和排查建议。

本项目适用于账号密码登录的 FortiGate SSL VPN。macOS 使用 [openfortivpn](https://github.com/adrienverge/openfortivpn)，Windows 使用带补丁的 [FortiRustVPN](https://github.com/radrichard/fortirustvpn) 和 [Wintun](https://www.wintun.net/)。本工具不支持 OpenVPN 的 `.ovpn` 文件，也不提供 VPN 服务器或账号。若组织要求单点登录、交互式多因素认证、终端合规检查或指定客户端，请先咨询管理员。

## 下载与安装

两个平台都需要管理员授权。下载后请用下方命令计算安装包的 SHA-256，并与 [SHA256SUMS.txt](https://github.com/jim952711-creator/TunnelMend/releases/download/v0.1.3/SHA256SUMS.txt) 核对。

| 平台 | 下载 | 安装说明 |
| --- | --- | --- |
| macOS 12 及以上，Apple 芯片和 Intel | [通用 DMG](https://github.com/jim952711-creator/TunnelMend/releases/download/v0.1.3/TunnelMend-macOS-universal-0.1.3.dmg) | 将 TunnelMend 拖入“应用程序”。使用 `brew install openfortivpn` 安装客户端，或在已安装 Homebrew 时点击“安装组件”。应用采用临时签名，未经 Apple 公证。 |
| Windows 10 / 11 x64 | [安装程序 v0.1.3](https://github.com/jim952711-creator/TunnelMend/releases/download/v0.1.3/TunnelMend-Windows-x64-Setup-0.1.3.exe) | 需要中文字体和 OpenGL 支持。安装程序未做发布者签名，安装时会联网从官网下载 Wintun 0.14.1 并校验压缩包。 |

在下载目录中，macOS 用户可在终端运行以下命令。

```sh
shasum -a 256 TunnelMend-macOS-universal-0.1.3.dmg
```

Windows 用户可在 PowerShell 中运行以下命令。

```powershell
Get-FileHash .\TunnelMend-Windows-x64-Setup-0.1.3.exe -Algorithm SHA256
```

**macOS 升级提示** · 替换应用前，请先断开连接并退出 TunnelMend。安装后打开“连接配置”，点一次“保存配置”，把原有 VPN 密码迁移到登录钥匙串。如果之前开启了“始终允许”，升级后请打开“连接配置”，点击“重新授权”以更新 **TunnelMend Helper**。

## 第一次连接

1. 向管理员取得网关、端口和服务器证书的 SHA-256 指纹，打开“连接配置”。
2. 参照下表填写。修改网关、端口或指纹会清空密码输入框，macOS 上修改用户名也会清空密码输入框，请最后输入密码。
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

## 流量看板

点击“流量看板”，或在已连接时点击概览中的实时网速。点击图表右上角的时间范围，选择最近 1 分钟到 30 天的预设时段，包括“7 天”和“30 天”。也可以按 `YYYY-MM-DD HH:mm` 输入本地起止时间，每次最多查询 30 天。

应用运行且 VPN 已连接时，约每 4 秒采样一次 VPN 网卡。图表会标出下载和上传速率、峰值及累计用量，缺少数据的时段留空，平均速率只计算有采样的时长。

历史记录保存在配置文件旁的 `traffic-v1` 目录中，断开、重连和重启后仍可查看。直接升级会继续使用已有记录，历史不会自动过期。Windows 卸载程序会删除这些记录。

## 隐私与反馈

**macOS 版**在点击「保存配置」时将 VPN 密码存入登录钥匙串。已有配置请先断开 VPN，再保存一次完成迁移。手动连接时读取一次密码，自动重连复用受限的会话配置，不弹出密码提示。正常断开后会话配置会被删除。

升级后首次保存前，旧版 `~/.config/tunnelmend/desktop.conf` 仍可能包含明文密码。保存成功后，桌面配置文件不再包含 VPN 密码。Windows 仍将密码明文保存在 `C:\Program Files\TunnelMend\data\desktop.toml`，仅限 SYSTEM 和管理员访问。

[反馈问题](https://github.com/jim952711-creator/TunnelMend/issues)时，请提供系统版本、应用版本、脱敏后的错误码和复现步骤。请移除组织名称、内网地址、凭据、证书和令牌，切勿上传原始日志、配置或未脱敏的截图。

**开发者** · Jim · [jim952711@gmail.com](mailto:jim952711@gmail.com)

[桌面版源码与测试](desktop/README.zh-CN.md) · [可选命令行脚本](legacy/README.zh-CN.md) · [Apache License 2.0](LICENSE) · [第三方组件](desktop/README.zh-CN.md#第三方组件)

## 免责声明

TunnelMend 是独立开源项目，与 Fortinet 无隶属关系，未获得其赞助或背书。产品名称和商标归各自权利人所有。请仅在获得授权的网络中使用，并遵守所在组织的管理规定。

本软件依据 [Apache License 2.0](LICENSE) 按现状提供，不保证连接速度、服务连续性或特定内网站点的可用性。VPN 连接可能改变路由和 DNS 设置，用于关键业务前请先在获准的环境中测试。
