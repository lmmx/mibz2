#!/bin/bash
set -euo pipefail
grep -qw popcnt /proc/cpuinfo
D=$(dirname "$(realpath "$0")")
cd "$(git rev-parse --show-toplevel)"
cargo build --locked --release --features moonshot --lib
args=(--edition=2021 -C opt-level=3 -C debuginfo=1 -C target-feature=+popcnt -L dependency=target/release/deps
    --extern mibz2=target/release/libmibz2.rlib "$D/fast16.rs")
rustc "${args[@]}" --test -o target/fast16-tests
target/fast16-tests
rustc "${args[@]}" -o target/fast16
