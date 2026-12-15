#!/usr/bin/env bash
set -euo pipefail
D=$(realpath "$1")
shift
mkdir -p "$D"
for side in stock candidate;do
    mkdir -p "$D/$side"
    git -C ../../.. archive fa58a02f948b4ba323f9a0353b4d52ce56875512 Cargo.lock Cargo.toml rust-toolchain.toml README.md src tests examples benches research/composition-probes/cycle-tape-emitter-i9 |tar xf - -C "$D/$side"
    if [ "$side" = candidate ]; then python3 -B promote.py "$D/$side" "$@"; fi
    (cd "$D/$side" && cargo build --locked --release --example ab)
done
