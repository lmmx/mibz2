#!/usr/bin/env bash
# Run from the repository root; Rust 1.99.1 and lbzip2 must be on PATH.
set -euo pipefail
root=$(pwd)
mkdir -p target/worker-rescue/bin target/worker-rescue/base target/worker-rescue/full
base=4506ffb56623d8329729e1c764a0b01cf3031473
full=d73352924abc07102f7e9c8e1198f26f991570d7
git archive "$base" | tar -x -C target/worker-rescue/base
git archive "$full" | tar -x -C target/worker-rescue/full
for arm in base full candidate; do
  export CARGO_TARGET_DIR="$root/target/worker-rescue/build-$arm"
  src="$root/target/worker-rescue/$arm"
  if [[ $arm == candidate ]]; then src=$root; fi
  cargo build --manifest-path "$src/Cargo.toml" --locked --release -j 1 --example ab --example windows
  cp "$CARGO_TARGET_DIR/release/examples/ab" "target/worker-rescue/bin/ab-$arm"
done
cp "$CARGO_TARGET_DIR/release/examples/windows" target/worker-rescue/bin/windows
sha256sum target/worker-rescue/bin/*
