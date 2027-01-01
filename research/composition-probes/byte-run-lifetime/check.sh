#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
root=$(realpath "$1")
dir=$(realpath "$2")
cp verify.rs "$root/reuseD/examples/verify.rs"
cd "$root/reuseD"
export RUSTFLAGS=
cargo build --locked --release --example verify
target/release/examples/verify "$root/data" wiki reverse half text random r4 r20 r255 giant > "$dir/verify.txt"
taskset -c 1-4 cargo test --locked --release --lib > "$dir/lib4.txt"
