#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
vendor="$root/vendor/tinyasr"
if [ ! -f "$vendor/Cargo.toml" ]; then
  mkdir -p "$root/vendor"
  git clone --filter=blob:none https://github.com/dkaraush/tinyasr.git "$vendor"
  git -C "$vendor" checkout 27a9038d667b49350b529dfcadb45c210f98be75
fi
if [ ! -f "$vendor/Cargo.toml" ] || [ ! -d "$vendor/src" ]; then
  echo "TinyASR sources are missing from $vendor" >&2
  exit 1
fi
