#!/usr/bin/env bash
set -euo pipefail

p=research/composition-probes/direct-chunk-collective-crc

echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2" | sha256sum -c -

RUSTUP_AUTO_INSTALL=0 cargo build --release --locked --offline --lib

# 1. Exhaustive unit tests (lengths 0..=1024, alignments 0..16, all 65,536 RLE1 pairs,
#    300 random multi-piece permutations, scalar parity, bit-flip & swap corruption tests)
RUSTUP_AUTO_INSTALL=0 rustc --edition 2021 -O -D warnings --test \
  --extern mibz2=target/release/libmibz2.rlib \
  "$p/simd_crc.rs" -o target/simd_crc_test
./target/simd_crc_test --nocapture

# 2. Build audited SIMD kernel library
RUSTUP_AUTO_INSTALL=0 rustc --edition 2021 -O -D warnings \
  --crate-type rlib --crate-name simd_crc \
  --extern mibz2=target/release/libmibz2.rlib \
  "$p/simd_crc.rs" -o target/libsimd_crc.rlib

# 3. Compile all three #![forbid(unsafe_code)] benchmark & verification drivers
for drv in bench_w1_w2 selector_codesign bench_w3; do
  RUSTUP_AUTO_INSTALL=0 rustc --edition 2021 -O -D warnings \
    -L target/release -L dependency=target/release/deps \
    --extern mibz2=target/release/libmibz2.rlib \
    --extern simd_crc=target/libsimd_crc.rlib \
    "$p/$drv.rs" -o "target/$drv"
done

# 4. Run full verification & paired benchmarks
./target/bench_w1_w2
./target/selector_codesign
./target/bench_w3
