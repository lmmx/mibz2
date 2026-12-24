#!/usr/bin/env bash
# Overlay #3940's head in OUT, add the probe, and build it in both layouts (src/ is not edited).
# Usage: build.sh OUT
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); root=$(git -C "$here" rev-parse --show-toplevel); out=$1
pin=c92ce3b1f27f
rm -rf "$out/overlay"; mkdir -p "$out/overlay"
git -C "$root" archive "$pin" src examples benches tests Cargo.toml Cargo.lock README.md rust-toolchain.toml | tar -x -C "$out/overlay"
python3 -I "$here/overlay.py" "$out/overlay" "$here"
cd "$out/overlay"
CARGO_TARGET_DIR=$out/t-default cargo build --release --example flushbits & a=$!
CARGO_TARGET_DIR=$out/t-jcc RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries' cargo build --release --example flushbits & b=$!
wait $a; wait $b
