#!/usr/bin/env bash
set -euo pipefail

version="${1:-}"
arch="${2:-}"
machine="${3:-}"

if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "Version must look like 0.1.0, got ${version:-empty}" >&2
  exit 1
fi
if [[ "$arch" != "x64" && "$arch" != "arm64" ]]; then
  echo "Arch must be x64 or arm64, got ${arch:-empty}" >&2
  exit 1
fi

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
bin="$root/Server/target/release/transcriptico-server"
readme="$root/Server/README.md"
license="$root/Server/LICENSE"

if [ ! -x "$bin" ]; then
  echo "Missing $bin" >&2
  exit 1
fi
if [ ! -f "$readme" ] || [ ! -f "$license" ]; then
  echo "Missing Server README or LICENSE" >&2
  exit 1
fi

file "$bin"
if [ -n "$machine" ]; then
  reported="$(readelf -h "$bin" | sed -n 's/^[[:space:]]*Machine:[[:space:]]*//p')"
  if [ "$reported" != "$machine" ]; then
    echo "$bin has ELF machine $reported, expected $machine for $arch" >&2
    exit 1
  fi
fi

mkdir -p "$root/dist/stage-server"
rm -rf "$root/dist/stage-server/"*
cp "$bin" "$root/dist/stage-server/transcriptico-server"
cp "$readme" "$root/dist/stage-server/README.md"
cp "$license" "$root/dist/stage-server/LICENSE"
chmod +x "$root/dist/stage-server/transcriptico-server"

asset="$root/dist/transcriptico-server-${version}-linux-${arch}.tar.gz"
tar -C "$root/dist/stage-server" -czf "$asset" transcriptico-server README.md LICENSE
echo "Staged $asset ($(stat -c%s "$asset") bytes)"
