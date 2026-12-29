# TunnelMend desktop

[Simplified Chinese](README.zh-CN.md) · [Install and configure](../README.md)

The desktop app uses Rust and egui. Local profile handling lives in [profile.rs](src/profile.rs) and error summaries in [diagnostics.rs](src/diagnostics.rs). Building and testing require no VPN credentials.

## Build v0.1.3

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

## Traffic dashboard

Open the **Traffic Dashboard** and click the time range above the chart. Choose a rolling window from 1 minute to 30 days, or enter local start and end times in `YYYY-MM-DD HH:mm` format. The final minute is included. A custom query can cover any saved period up to 30 days.

The app samples VPN interface counters roughly every four seconds. Usage and peaks follow the selected period. Historical averages exclude gaps. Reconnecting, resetting counters and restarting the app leave earlier samples intact. Recording starts with v0.1.2 and stops when the app exits.

Daily TSV files in `traffic-v1` next to the desktop profile contain UTC timestamps, elapsed milliseconds, byte deltas and a gap flag. They stay local and have no automatic expiry. The Windows uninstaller removes them.

## System integration

On macOS, TunnelMend uses the login Keychain for newly saved VPN passwords. The lookup is scoped to the gateway, port, certificate fingerprint and account. Changing any of these fields requires a new password. Only an explicit connection reads it. If access is denied, the connection stops. The helper receives the session configuration over its existing socket. With per-connection authorization, a mode `0600` temporary file is removed after the authorization request. The worker retries from its own private session file and never opens the Keychain.

- **macOS** uses launchd and openfortivpn. The worker monitors the PPP process, interface and address, with LCP echo checks on compatible gateways. The optional persistent permission requires Xcode Command Line Tools. In macOS Login Items, look for **TunnelMend Helper**. Disconnect and revoke the permission before removing the app.
- **Windows** uses the on-demand `TunnelMendDesktop` task, Wintun and a worker progress timeout. Login and tunnel setup verify the configured certificate fingerprint and validity period. Quit from the tray before uninstalling. The uninstaller removes local app settings and logs.

## Third-party components

- [openfortivpn](https://github.com/adrienverge/openfortivpn) is installed separately on macOS.
- The [FortiRustVPN revision](https://github.com/radrichard/fortirustvpn/tree/d537d463bf2eb97f846ac9a79798be6ccb68512f) retains its [MIT license](scripts/FortiRustVPN-LICENSE.txt). The [patch](scripts/fortirustvpn.patch) and companion modules cover TLS checks, tunnel health, shutdown and error summaries.
- The Windows [installation script](scripts/install-wintun.ps1) downloads [Wintun 0.14.1](https://www.wintun.net/) and checks the archive hash before extracting the unmodified driver and license.
- See [Cargo.lock](Cargo.lock) and the engine patch for Rust dependencies. Each component retains its own license.
