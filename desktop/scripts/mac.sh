#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
source scripts/build-paths.sh
export MACOSX_DEPLOYMENT_TARGET=12.0
mkdir -p dist .build/AppIcon.iconset
for arch in aarch64 x86_64; do
  cargo build --locked --release --target "$arch-apple-darwin"
done
app="dist/TunnelMend.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
lipo -create target/{aarch64,x86_64}-apple-darwin/release/tunnelmend -output "$app/Contents/MacOS/TunnelMend"
cp ../LICENSE "$app/Contents/Resources/LICENSE.txt"
cp assets/Info.plist "$app/Contents/"
sips -s format png assets/icon.svg --out .build/icon.png >/dev/null
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" .build/icon.png --out ".build/AppIcon.iconset/icon_${size}x${size}.png" >/dev/null
  sips -z "$((size*2))" "$((size*2))" .build/icon.png --out ".build/AppIcon.iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns .build/AppIcon.iconset -o "$app/Contents/Resources/AppIcon.icns"
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
ditto -c -k --keepParent "$app" "dist/TunnelMend-macOS-universal.zip"
