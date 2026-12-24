#!/bin/bash
set -euo pipefail
D=$(dirname "$(realpath "$0")")
cd "$(git rev-parse --show-toplevel)"
cargo build --locked --release --features moonshot --lib
args=(--edition=2021 -C opt-level=3 -C debuginfo=1 -L dependency=target/release/deps
    --extern mibz2=target/release/libmibz2.rlib --cfg pruned --cfg collapse "$D/frontier.rs")
rustc "${args[@]}" --test -o target/collapse-tests
target/collapse-tests
rustc "${args[@]}" -o target/collapse
