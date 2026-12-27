# Run as the logged-in user. Produce a standalone copy, never ask launchd
# to execute a mutable Homebrew binary or load a library from its prefix.
set -eu
export PATH=/usr/bin:/bin:/usr/sbin:/sbin
cd "$1"
cp -L "$2" openfortivpn
deps() {
    otool -L "$1" | awk 'NR>1 && /compatibility version/ {print $1}'
}
for kind in ssl crypto; do
    dep=$(deps openfortivpn | grep -E "^/(opt/homebrew|usr/local)/.*/lib$kind[.0-9]*[.]dylib$")
    test -f "$dep"
    cp -L "$dep" "$kind.dylib"
done
for bin in openfortivpn ssl.dylib crypto.dylib; do
    chmod 700 "$bin"
    if [ "$bin" != openfortivpn ]; then install_name_tool -id "@loader_path/$bin" "$bin"; fi
    for lib in $(deps "$bin"); do
        case "$lib" in
            /usr/lib/*|/System/Library/*|@loader_path/ssl.dylib|@loader_path/crypto.dylib) continue ;;
            */libssl.*dylib) target=ssl ;;
            */libcrypto.*dylib) target=crypto ;;
            *) exit 1 ;;
        esac
        install_name_tool -change "$lib" "@loader_path/$target.dylib" "$bin"
    done
    for lib in $(deps "$bin"); do
        case "$lib" in
            /usr/lib/*|/System/Library/*|@loader_path/ssl.dylib|@loader_path/crypto.dylib) ;;
            *) exit 1 ;;
        esac
    done
    codesign --force --sign - "$bin"
    codesign --verify --strict "$bin"
done
codesign --force --options runtime --sign - control
env -i PATH="$PATH" OPENSSL_CONF=/dev/null ./openfortivpn --version >/dev/null
