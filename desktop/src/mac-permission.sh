# Invoked only during an explicit grant or revocation in the settings panel.
set -eu
export PATH=/usr/bin:/bin:/usr/sbin:/sbin
umask 077
cd /
label=local.tunnelmend.desktop.control
base=/Library/PrivilegedHelperTools
dest=$base/$label
plist=/Library/LaunchDaemons/$label.plist
socket=/private/var/run/$label.sock
fail() { echo "TUNNELMEND_$1" >&2; exit 1; }
loaded() { launchctl print "system/$label" >/dev/null 2>&1; }
mkdir -p "$base"
[ ! -L "$dest" ] && [ ! -L "$plist" ] || fail HELPER
mkdir "$base/.$label.lock" 2>/dev/null || fail BUSY
stage=
trap 'if [ -n "$stage" ]; then rm -rf "$stage"; fi; rmdir "$base/.$label.lock"' EXIT
unload() {
    if loaded; then
        launchctl bootout "system/$label" || fail HELPER
        count=50
        while loaded; do
            [ "$count" -gt 0 ] || fail BUSY
            sleep 0.1
            count=$((count - 1))
        done
    fi
    rm -f "$socket" "$plist"
}
if [ "$1" = revoke ]; then
    unload
    rm -rf "$dest"
    exit 0
fi
[ "$1" = grant ] || fail HELPER
uid=$2
hash=$3
src=$4
expected=$5
case "$uid" in ''|0|*[!0-9]*) fail HELPER ;; esac
case "$hash" in *[!0-9a-f]*) fail HELPER ;; esac
[ "${#hash}" = 40 ] || fail HELPER
stage=$(mktemp -d "$base/.$label.XXXXXXXX")
for file in control service.sh openfortivpn ssl.dylib crypto.dylib; do
    cat "$src/$file" > "$stage/$file"
done
actual=$(cd "$stage"; shasum -a 256 control service.sh openfortivpn ssl.dylib crypto.dylib)
[ "$actual" = "$expected" ] || fail HELPER
# macOS uses the installed executable name in Login Items.
helper="TunnelMend Helper"
mv "$stage/control" "$stage/$helper"
chmod 700 "$stage/$helper" "$stage/openfortivpn"
printf '%s %s\n' "$uid" "$hash" > "$stage/owner"
chmod 644 "$stage/owner"
chmod 755 "$stage"
job=$stage/control.plist
plutil -create xml1 "$job"
plutil -insert Label -string "$label" "$job"
plutil -insert ProgramArguments -array "$job"
plutil -insert ProgramArguments.0 -string "$dest/$helper" "$job"
plutil -insert ProgramArguments.1 -string "$uid" "$job"
plutil -insert ProgramArguments.2 -string "$hash" "$job"
plutil -insert Sockets -dictionary "$job"
plutil -insert Sockets.Control -dictionary "$job"
plutil -insert Sockets.Control.SockPathName -string "$socket" "$job"
plutil -insert Sockets.Control.SockPathOwner -integer "$uid" "$job"
plutil -insert Sockets.Control.SockPathMode -integer 384 "$job"
plutil -insert ThrottleInterval -integer 1 "$job"
plutil -lint "$job" >/dev/null
chmod 644 "$job"
unload
rm -rf "$dest"
mv "$stage" "$dest"
stage=
mv "$dest/control.plist" "$plist"
launchctl bootstrap system "$plist" || fail HELPER
