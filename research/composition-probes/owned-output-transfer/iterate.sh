#!/bin/bash
set -eu
cd "$(dirname "$0")"
work=$(realpath "$1")
shift
export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
export CARGO_TARGET_DIR=$work/shared
for arm in "$@"; do
  src=$work/$arm
  python3 stage.py "$src" "$arm" --trace
  cargo build --manifest-path "$src/Cargo.toml" --locked --release --example transfer -j4
  mkdir -p "$src/target/release/examples"
  cp "$CARGO_TARGET_DIR/release/examples/transfer" "$src/target/release/examples/"
done
