#!/bin/bash
# Run the actual PPP codec and data pump on a virtual clock, without Win32.
set -eu
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
testdir=.build/health-tests
mkdir -p "$testdir/src"
cp .build/fortirustvpn/Cargo.lock "$testdir/Cargo.lock"
cp .build/fortirustvpn/src/ppp.rs scripts/tunnel_health.rs "$testdir/src/"
cat > "$testdir/Cargo.toml" <<'TOML'
[package]
name = "vpn-tunnel-tests"
version = "0.1.0"
edition = "2024"
[dependencies]
anyhow = "1"
tracing = "0.1"
tokio = { version = "1", features = ["io-util","rt","macros","sync","test-util","time"] }
TOML
cat > "$testdir/src/lib.rs" <<'RS'
pub mod ppp;
pub mod tunnel_health;
mod tunnel {
    pub type TunnelStream = tokio::io::DuplexStream;
}
RS
cargo test --manifest-path "$testdir/Cargo.toml"
