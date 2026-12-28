# TunnelMend command-line scripts

[Simplified Chinese](README.zh-CN.md) · [Desktop guide](../README.md)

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
