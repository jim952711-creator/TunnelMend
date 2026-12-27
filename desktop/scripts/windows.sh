#!/bin/bash
# Cross-build on macOS with llvm-mingw on PATH and NSIS installed.
set -eu
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PWD/.build/llvm/bin:$PATH"
source scripts/build-paths.sh
target=x86_64-pc-windows-gnullvm
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=x86_64-w64-mingw32-clang
export CC_x86_64_pc_windows_gnullvm=x86_64-w64-mingw32-clang
export AR_x86_64_pc_windows_gnullvm=llvm-ar
mkdir -p .build/package dist
if ! command -v x86_64-w64-mingw32-clang >/dev/null; then
    archive=.build/llvm-mingw-20261215-ucrt-macos-universal.tar.xz
    if ! test -f "$archive"; then
        curl -fLsS --retry 2 "https://github.com/mstorsjo/llvm-mingw/releases/download/20261215/${archive##*/}" -o "$archive.part"
        mv "$archive.part" "$archive"
    fi
    echo "b4351e7d29b9b0a706802a29e9006b0c617e06608d8d781d521d463c783bf46c  $archive" | shasum -a 256 -c -
    mkdir -p .build/llvm
    tar -xf "$archive" --strip-components=1 -C .build/llvm
fi
src=.build/fortirustvpn
rev=d537d463bf2eb97f846ac9a79798be6ccb68512f
if ! test -d "$src"; then
    git init -q "$src"
    git -C "$src" fetch --depth=1 https://github.com/radrichard/fortirustvpn.git "$rev"
    git -C "$src" checkout --detach FETCH_HEAD
fi
test "$(git -C "$src" rev-parse HEAD)" = "$rev"
if git -C "$src" apply --check "$PWD/scripts/fortirustvpn.patch" 2>/dev/null; then
    git -C "$src" apply "$PWD/scripts/fortirustvpn.patch"
else
    git -C "$src" apply --reverse --check "$PWD/scripts/fortirustvpn.patch"
fi
cp src/diagnostics.rs scripts/gateway_tls.rs scripts/tunnel_health.rs "$src/src/"
cargo build --locked --release --target "$target"
cargo build --locked --release --target "$target" --manifest-path "$src/Cargo.toml"
cp "target/$target/release/tunnelmend.exe" .build/package/TunnelMend.exe
cp "$src/target/$target/release/fortirustvpn.exe" .build/package/
makensis -V2 scripts/setup.nsi
(cd dist && shasum -a 256 TunnelMend-* >SHA256SUMS.txt)
