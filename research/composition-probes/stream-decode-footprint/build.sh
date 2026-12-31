#!/usr/bin/env bash
# Build a paid arm. Pass absolute scratch path, arm (base, q or overlay), layout (D or J).
set -euo pipefail
w=$1
name=$2
layout=$3
p=$(cd "$(dirname "$0")" && pwd)
case "$layout" in
  D) export RUSTFLAGS="" ;;
  J) export RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp" ;;
  *) exit 2 ;;
esac
export CARGO_TARGET_DIR="$w/build-$name-$layout"
test ! -e "$CARGO_TARGET_DIR"
mkdir -p "$w/bin"
cd "$w/$name"
cargo build --offline --locked --release --example ab
cp "$CARGO_TARGET_DIR/release/examples/ab" "$w/bin/$name-$layout"
deps="$CARGO_TARGET_DIR/release/deps"
rustc --edition=2021 -C opt-level=3 -C lto=fat -C codegen-units=1 \
  $RUSTFLAGS "$p/reader.rs" --extern mibz2="$deps/libmibz2.rlib" \
  -L dependency="$deps" -o "$w/bin/$name-$layout-check"
