#!/usr/bin/env bash
set -euo pipefail

mkdir -p dist

TARGETS=(
  "x86_64-unknown-linux-gnu:guess-game-linux-x86_64"
  "aarch64-unknown-linux-musl:guess-game-linux-arm64"
)

for entry in "${TARGETS[@]}"; do
  target="${entry%%:*}"
  artifact="${entry##*:}"

  echo "==> Building $target -> dist/$artifact"
  rustup target add "$target"
  cargo build --release --target "$target"

  cp "target/$target/release/guess-game" "dist/$artifact"
done

echo "Done. Binaries in dist/:"
ls -lh dist/
