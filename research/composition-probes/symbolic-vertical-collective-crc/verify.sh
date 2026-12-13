#!/usr/bin/env bash
# Reproducible local exactness verification and benchmark screen for
# symbolic-vertical-collective-crc. No workstation dispatch or src/ edits.
set -euo pipefail

p=research/composition-probes/symbolic-vertical-collective-crc
input=corpora/wikidata.bz2
want_sha=82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915

mkdir -p target/svcc
cargo build --release --locked --lib

rustc --edition 2021 -O -D warnings --test \
  --extern mibz2=target/release/libmibz2.rlib \
  -L dependency=target/release/deps \
  "$p/bench_verify.rs" \
  -o target/svcc/bench_verify_test

rustc --edition 2021 -O -D warnings \
  --extern mibz2=target/release/libmibz2.rlib \
  -L dependency=target/release/deps \
  "$p/bench_verify.rs" \
  -o target/svcc/bench_verify

target/svcc/bench_verify_test

if [[ "${1:-}" == "--run" ]]; then
  echo "$want_sha  $input" | sha256sum -c -
  target/svcc/bench_verify "${2:-all}"
fi
