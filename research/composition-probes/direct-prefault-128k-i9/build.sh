#!/usr/bin/env bash
# Build default and 32-byte-aligned examples/ab (and optional checks) from exact v0.5.35 pin.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=$1
pin=$2
build_checks=${3:-0}
src=$out/src
python3 "$here/stage.py" "$src" "$pin"
extra=()
[ "$build_checks" = "1" ] && extra=(--example checks)
cargo build --locked --release --manifest-path "$src/Cargo.toml" --target-dir "$out/default" --example ab "${extra[@]}"
RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries' \
  cargo build --locked --release --manifest-path "$src/Cargo.toml" --target-dir "$out/jcc32" --example ab "${extra[@]}"
