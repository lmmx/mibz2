#!/bin/bash
set -euo pipefail
D=$(dirname "$(realpath "$0")")
cd "$(git rev-parse --show-toplevel)"
cargo build --locked --release --features moonshot --lib
rustc --edition=2021 -C opt-level=3 -C debuginfo=1 -L dependency=target/release/deps \
    --extern mibz2=target/release/libmibz2.rlib --cfg overlap "$D/frontier.rs" --test -o target/overlap-tests
target/overlap-tests
for variant in normal pop; do
    features=()
    if [[ $variant = pop ]]; then features=(-C target-feature=+popcnt); fi
    rustc --edition=2021 -C opt-level=3 -C debuginfo=1 -L dependency=target/release/deps \
        --extern mibz2=target/release/libmibz2.rlib --cfg overlap "${features[@]}" "$D/frontier.rs" -o "target/overlap-$variant"
done
