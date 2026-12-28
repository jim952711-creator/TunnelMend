#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
app="dist/TunnelMend.app"
out="TunnelMend-macOS-universal.dmg"
export VPN_DMG_COMPACT=0
if [[ ${1:-} = --compact ]]; then
  export VPN_DMG_COMPACT=1
  app=".build/compact/TunnelMend.app"
  out="TunnelMend-macOS-universal-0.1.1.dmg"
fi
codesign --verify --strict "$app"
for cpu in arm64 x86_64; do lipo -archs "$app/Contents/MacOS/TunnelMend" | grep -qw "$cpu"; done
if [[ ! -x .build/dmg-env/bin/dmgbuild ]]; then
  uv venv .build/dmg-env
  uv pip install --python .build/dmg-env/bin/python dmgbuild==2.0.0
fi
swift scripts/dmg-background.swift
stage=$(mktemp -d "$PWD/.build/dmg.XXXXXX")
.build/dmg-env/bin/dmgbuild -s scripts/dmg-settings.py "TunnelMend" "$stage/$out"
hdiutil verify "$stage/$out"
mkdir "$stage/mount"
hdiutil attach -readonly -nobrowse -mountpoint "$stage/mount" "$stage/$out"
trap 'hdiutil detach "$stage/mount"' EXIT
test "$(readlink "$stage/mount/Applications")" = "/Applications"
codesign --verify --strict "$stage/mount/TunnelMend.app"
diff -rq "$app" "$stage/mount/TunnelMend.app"
hdiutil detach "$stage/mount"
trap - EXIT
mv "$stage/$out" "dist/$out"
(cd dist; shasum -a 256 TunnelMend-* >SHA256SUMS.txt)
