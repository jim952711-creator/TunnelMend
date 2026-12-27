#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
source scripts/build-paths.sh
export MACOSX_DEPLOYMENT_TARGET=12.0
for arch in aarch64 x86_64; do
    cargo build --locked --profile compact --target "$arch-apple-darwin"
done
app=".build/compact/TunnelMend.app"
icons=".build/compact/AppIcon.iconset"
mkdir -p dist "$app/Contents/MacOS" "$app/Contents/Resources" "$icons"
lipo -create target/{aarch64,x86_64}-apple-darwin/compact/tunnelmend -output "$app/Contents/MacOS/TunnelMend"
cp ../LICENSE "$app/Contents/Resources/LICENSE.txt"
cp assets/Info.plist "$app/Contents/"
sips -s format png assets/icon.svg --out .build/compact/icon.png >/dev/null
for size in 16 32 128 256; do
    sips -z "$size" "$size" .build/compact/icon.png --out "$icons/icon_${size}x${size}.png" >/dev/null
    sips -z "$((size*2))" "$((size*2))" .build/compact/icon.png --out "$icons/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/AppIcon.icns"
codesign --force --options runtime --sign - "$app"
scripts/dmg.sh --compact
