#!/usr/bin/env bash
# Overlay the checkout's shipped src/ in OUT, add the probe, and build it in both layouts.
# Usage: build.sh OUT   (the repository's own src/ is never edited)
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); root=$(git -C "$here" rev-parse --show-toplevel); out=$1
rm -rf "$out/overlay"; mkdir -p "$out/overlay"
git -C "$root" archive HEAD src examples benches tests Cargo.toml Cargo.lock README.md rust-toolchain.toml | tar -x -C "$out/overlay"
python3 -I "$here/overlay.py" "$out/overlay" "$here"
cd "$out/overlay"
CARGO_TARGET_DIR=$out/t-default cargo build --release --example fused1t &
CARGO_TARGET_DIR=$out/t-jcc RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries' cargo build --release --example fused1t &
wait -n; wait -n
