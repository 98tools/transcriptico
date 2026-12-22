#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=android-env.sh
source "$root/scripts/android-env.sh"
"$root/scripts/fetch-tinyasr.sh"

sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/.local/opt/android-sdk}}"
ndk="${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-}}"
if [ -z "$ndk" ] || [ ! -d "$ndk" ]; then
  if [ -d "$sdk/ndk/27.1.12297006" ]; then
    ndk="$sdk/ndk/27.1.12297006"
  else
    ndk="$(find "$sdk/ndk" -mindepth 1 -maxdepth 1 -type d 2>/dev/null | sort -V | tail -n 1 || true)"
  fi
fi
if [ -z "$ndk" ] || [ ! -d "$ndk" ]; then
  echo "Android NDK not found under $sdk/ndk" >&2
  exit 1
fi

prebuilt=""
for host in linux-x86_64 linux-aarch64 darwin-arm64 darwin-x86_64; do
  if [ -d "$ndk/toolchains/llvm/prebuilt/$host/bin" ]; then
    prebuilt="$ndk/toolchains/llvm/prebuilt/$host/bin"
    break
  fi
done
if [ -z "$prebuilt" ]; then
  echo "Android NDK toolchain not found in $ndk" >&2
  exit 1
fi

export PATH="$HOME/.cargo/bin:$PATH"
build_one() {
  local abi="$1" target="$2" clang="$3"
  if [ ! -x "$prebuilt/$clang" ]; then
    echo "Missing NDK compiler $prebuilt/$clang" >&2
    exit 1
  fi
  export "CARGO_TARGET_$(echo "$target" | tr '[:lower:]-' '[:upper:]_')_LINKER=$prebuilt/$clang"
  cargo build --manifest-path "$root/native/engine/Cargo.toml" --release --locked --target "$target"
  mkdir -p "$root/modules/transcriptico/android/src/main/jniLibs/$abi"
  cp "$root/native/engine/target/$target/release/libtranscriptico_engine.so" \
    "$root/modules/transcriptico/android/src/main/jniLibs/$abi/"
}
build_one arm64-v8a aarch64-linux-android aarch64-linux-android24-clang
build_one x86_64 x86_64-linux-android x86_64-linux-android24-clang
echo "Android engine libraries are in modules/transcriptico/android/src/main/jniLibs"
echo "Using Android NDK $ndk"
