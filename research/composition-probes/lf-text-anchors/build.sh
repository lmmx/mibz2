#!/bin/bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
D=research/composition-probes/lf-text-anchors
cargo build --locked --release --features moonshot --lib
for candidate in "$@"; do
  rustc --edition=2021 -C opt-level=3 -C debuginfo=1 -L dependency=target/release/deps \
    --extern mibz2=target/release/libmibz2.rlib "$D/$candidate.rs" -o "target/$candidate"
done
