#!/bin/bash
set -eu
cd "$(dirname "$0")"
work=$(realpath "$1")
shift
export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
for arm in "$@"; do
  src=$work/$arm
  export CARGO_TARGET_DIR="$src/target"
  python3 stage.py "$src" "$arm" --trace
  cargo build --manifest-path "$src/Cargo.toml" --locked --release --example transfer -j4
done
