#!/usr/bin/env bash
# Build and run the desktop GUI (the default frontend).
#
#   script/run-gui.sh [--release] [--level easy|medium|hard]
#
# --release (or RELEASE=1) builds and runs the optimized binary.
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

release="${RELEASE:-0}"
if [ "${1:-}" = "--release" ]; then
  release=1
  shift
fi

if [ "$release" = 1 ]; then
  cargo build --release
  exec cargo run --release -- "$@"
else
  cargo build
  exec cargo run -- "$@"
fi
