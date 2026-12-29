# TunnelMend

**TunnelMend is a FortiGate SSL VPN client for macOS and Windows.** It monitors the tunnel, reconnects after a drop and charts upload and download speeds. The desktop interface is in Simplified Chinese.

[Simplified Chinese](README.zh-CN.md) · [Download v0.1.3](https://github.com/jim952711-creator/TunnelMend/releases/tag/v0.1.3) · [Build from source](desktop/README.md) · [Report an issue](https://github.com/jim952711-creator/TunnelMend/issues)

If TunnelMend helps you, please give the project a ⭐️ on GitHub!

## Why TunnelMend?

After a Wi-Fi change or a wake from sleep, a VPN process can still be running while the tunnel has stopped carrying traffic. If you've spent time waiting for FortiClient, reconnecting by hand or searching logs for a failed connection, TunnelMend puts those tasks in one place.

- **Check the tunnel.** See when the client is starting, waiting or connected. TunnelMend monitors the virtual interface, assigned IPv4 address and heartbeat responses where supported.
- **Recover from a drop.** During a session you start, the worker retries about five seconds after the client exits. Disconnecting or quitting stops retries.
- **Track traffic.** View live transfer rates, peak speeds and total data usage for a [selected time range](#traffic-dashboard).
- **Find the cause.** Use the menu bar or system tray to control the connection. Review recent events, error codes and troubleshooting suggestions in the app.

TunnelMend supports password-based FortiGate SSL VPN access. It uses [openfortivpn](https://github.com/adrienverge/openfortivpn) on macOS and a patched [FortiRustVPN](https://github.com/radrichard/fortirustvpn) with [Wintun](https://www.wintun.net/) on Windows. It does not import OpenVPN `.ovpn` files or provide a VPN server or account. Check with your administrator if your network requires SSO, interactive MFA, device compliance checks or a specific client.

## Download and install

| Platform | Installer | Requirements |
| --- | --- | --- |
| macOS 12 or later · Apple silicon and Intel | [Universal DMG](https://github.com/jim952711-creator/TunnelMend/releases/download/v0.1.3/TunnelMend-macOS-universal-0.1.3.dmg) | Install openfortivpn separately. The app is ad hoc signed and has not been notarized by Apple. |
| Windows 10 or 11 · x64 | [Windows installer v0.1.3](https://github.com/jim952711-creator/TunnelMend/releases/download/v0.1.3/TunnelMend-Windows-x64-Setup-0.1.3.exe) | Chinese fonts, OpenGL and internet access to download Wintun. The installer is unsigned. |

Both platforms require administrator approval. Before opening the installer, compare its SHA-256 hash with [SHA256SUMS.txt](https://github.com/jim952711-creator/TunnelMend/releases/download/v0.1.3/SHA256SUMS.txt).

**macOS** · Run this in the download directory, then open the DMG and drag TunnelMend into Applications. Install the client with `brew install openfortivpn` or use the Install Components button if Homebrew is available.

```sh
shasum -a 256 TunnelMend-macOS-universal-0.1.3.dmg
```

**Upgrading on macOS** · Disconnect and quit TunnelMend before replacing the app. After installing the new version, save the existing profile once to move its VPN password to the login Keychain. If you previously enabled Always Allow, open Connection Settings and select Reauthorize to update **TunnelMend Helper**.

**Windows** · Run this in PowerShell, then run the installer. It downloads Wintun 0.14.1 from the official site and verifies the archive before extracting the driver.

```powershell
Get-FileHash .\TunnelMend-Windows-x64-Setup-0.1.3.exe -Algorithm SHA256
```

## Connect for the first time

1. Ask your administrator for the gateway, port and SHA-256 server certificate fingerprint. Open **Connection Settings** (the third tab).
2. Fill in the fields below. Enter your password last. Changing the gateway, port or fingerprint clears it. On macOS, changing the username also clears it.
3. Choose **Save**, then **Connect VPN**. Once the status changes to **Connected**, test an internal service you are authorized to use.
4. Closing the window leaves the session running. Use **Disconnect**, **Stop retrying** or **Disconnect and quit** to stop it.

| Field | Example | What to enter |
| --- | --- | --- |
| Gateway | `vpn.example.org` | Hostname or IPv4 address without a scheme, port or path |
| Port | `443` | Port provided by your administrator |
| Fingerprint | 64 zeros in the examples | Verified SHA-256 fingerprint, 64 hexadecimal digits without colons |
| Username | `demo-user` | Your VPN username |
| Password | `YOUR_PASSWORD_HERE` | Enter it only on your device |

The [macOS](examples/macos.conf.example) and [Windows](examples/windows.toml.example) examples are placeholders. If the certificate changes, stop retrying and verify the new fingerprint through a trusted channel. Stop repeated login attempts to avoid an account lockout.

## Traffic dashboard

Open the second tab, or click the live transfer rates on the connection overview. Select the time range above the chart. Presets run from 1 minute to 30 days and include 7-day and 30-day views. For a specific period, enter local start and end times in `YYYY-MM-DD HH:mm` format. Each query can span up to 30 days.

While the app is running and connected, it samples VPN interface counters about every four seconds. The chart leaves gaps when samples are missing. Averages use only the time covered by samples.

Traffic history stays in the `traffic-v1` directory next to your profile. Disconnecting, reconnecting, restarting and upgrading in place preserve the existing records. They have no automatic expiry. The Windows uninstaller removes it.

## Privacy and feedback

**macOS** saves the VPN password in the login Keychain when you choose **Save**. For an existing profile, disconnect first and save once to migrate. Manual connections read the credential once. Automatic retries reuse the restricted session configuration without prompting. The service removes this file on normal disconnect.

After an upgrade, `~/.config/tunnelmend/desktop.conf` may still contain a plaintext password until you save the profile. A successful save removes the VPN password from this file. Windows stores it in plaintext in `C:\Program Files\TunnelMend\data\desktop.toml`, restricted to SYSTEM and administrators.

For [issues](https://github.com/jim952711-creator/TunnelMend/issues), include the OS, app version, sanitized error code and steps to reproduce. Remove organization names, internal addresses, credentials, certificates and tokens. Do not upload raw logs, profiles or unredacted screenshots.

**Developer** · Jim · [jim952711@gmail.com](mailto:jim952711@gmail.com)

[Desktop source and tests](desktop/README.md) · [Optional command-line scripts](legacy/README.md) · [Apache License 2.0](LICENSE) · [Third-party components](desktop/README.md#third-party-components)

## Disclaimer

TunnelMend is an independent project. It is not affiliated with, sponsored by or endorsed by Fortinet. Product names and trademarks belong to their respective owners. Use it only on networks you are authorized to access and in accordance with your organization's policies.

The software is provided as is under the [Apache License 2.0](LICENSE). Connection speed, uninterrupted service and access to individual internal sites are not guaranteed. VPN connections can change routes and DNS settings. Test in an approved environment before relying on the client for critical work.
