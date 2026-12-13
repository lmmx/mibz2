#!/usr/bin/env bash
set -euo pipefail

# Reproduces all unit tests, bit-exact 431-block Wikidata verification,
# frozen-protocol benchmarks (`bench.rs`), and post-#3178/#3183 addendum
# benchmarks (`bench_addendum.rs`) from the repository root.

p=research/composition-probes/unreduced-weight-algebraic-crc
echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2" | sha256sum -c -
cargo build --release --locked --offline --lib

rustc --edition 2021 -O --test --extern mibz2=target/release/libmibz2.rlib "$p/algebra.rs" -o target/test_wpip_algebra
./target/test_wpip_algebra

rustc --edition 2021 -O --extern mibz2=target/release/libmibz2.rlib "$p/bench.rs" -o target/bench_wpip_frozen
./target/bench_wpip_frozen corpora/wikidata.bz2

rustc --edition 2021 -O --extern mibz2=target/release/libmibz2.rlib "$p/bench_addendum.rs" -o target/bench_wpip_addendum
./target/bench_wpip_addendum corpora/wikidata.bz2
