#!/usr/bin/env bash
set -euo pipefail

# Reproduce all unit tests, exactness checks (431 Wikidata blocks, 12 streams,
# #3103 Priority-N 3.99M pieces across Row/Stable/Natural, #3102 two-order witnesses),
# and paired benchmarks from the repository root.

p=research/composition-probes/collective-fragment-verification
echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2" | sha256sum -c -
cargo build --release --locked --offline --lib

rustc --edition 2021 -O --test --extern mibz2=target/release/libmibz2.rlib "$p/collect.rs" -o target/test_collect
./target/test_collect

rustc --edition 2021 -O --extern mibz2=target/release/libmibz2.rlib "$p/bench.rs" -o target/bench_cfv
./target/bench_cfv
