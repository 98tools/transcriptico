#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
"$root/scripts/fetch-tinyasr.sh"
export PATH="$HOME/.cargo/bin:$PATH"
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
cargo build --manifest-path "$root/native/engine/Cargo.toml" --release --locked --target aarch64-apple-ios
cargo build --manifest-path "$root/native/engine/Cargo.toml" --release --locked --target aarch64-apple-ios-sim
# Device builds link the device archive. The simulator archive is kept beside it for local runs.
cp "$root/native/engine/target/aarch64-apple-ios/release/libtranscriptico_engine.a" \
  "$root/modules/transcriptico/ios/libtranscriptico_engine.a"
cp "$root/native/engine/target/aarch64-apple-ios-sim/release/libtranscriptico_engine.a" \
  "$root/modules/transcriptico/ios/libtranscriptico_engine-sim.a"
echo "iOS engine library copied into modules/transcriptico/ios"
