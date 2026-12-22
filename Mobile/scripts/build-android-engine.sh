#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=android-env.sh
source "$root/scripts/android-env.sh"
"$root/scripts/fetch-tinyasr.sh"
ndk="${ANDROID_NDK_HOME:-${ANDROID_HOME:-$HOME/.local/opt/android-sdk}/ndk/27.1.12297006}"
if [ ! -d "$ndk" ]; then
  echo "Android NDK not found at $ndk" >&2
  exit 1
fi
prebuilt="$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin"
if [ ! -d "$prebuilt" ]; then
  prebuilt="$ndk/toolchains/llvm/prebuilt/darwin-x86_64/bin"
fi
export PATH="$HOME/.cargo/bin:$PATH"
build_one() {
  local abi="$1" target="$2" clang="$3"
  export "CARGO_TARGET_$(echo "$target" | tr '[:lower:]-' '[:upper:]_')_LINKER=$prebuilt/$clang"
  cargo build --manifest-path "$root/native/engine/Cargo.toml" --release --target "$target"
  mkdir -p "$root/modules/transcriptico/android/src/main/jniLibs/$abi"
  cp "$root/native/engine/target/$target/release/libtranscriptico_engine.so" \
    "$root/modules/transcriptico/android/src/main/jniLibs/$abi/"
}
build_one arm64-v8a aarch64-linux-android aarch64-linux-android24-clang
build_one x86_64 x86_64-linux-android x86_64-linux-android24-clang
echo "Android engine libraries are in modules/transcriptico/android/src/main/jniLibs"
