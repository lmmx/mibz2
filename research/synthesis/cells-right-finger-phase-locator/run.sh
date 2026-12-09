#!/bin/sh
# Reproduce all verification, 233-block Wikidata benchmarks, and 5-block Cachegrind profiles
# for `grothendieckian-synthesis--cells-right-finger-phase-locator`.
#
# Usage (from repository root):
#   sh research/synthesis/cells-right-finger-phase-locator/run.sh /path/to/wikidata.bz2
#
# Needs a SHA-256-verified Wikidata corpus (`bench/wikidata.json`, SHA-256 82f65ace...)
# and copies standalone prototypes into examples/ temporarily (cleaned up on exit).
set -eu
d=research/synthesis/cells-right-finger-phase-locator
corpus=${1:-corpora/wikidata.bz2}

cleanup() {
  rm -f examples/right_finger_phase.rs examples/rescue_twochain_4ary.rs
}
trap cleanup EXIT

cp "$d/right_finger_phase.rs.txt" examples/right_finger_phase.rs
cp "$d/rescue_twochain_4ary.rs.txt" examples/rescue_twochain_4ary.rs

cargo build -q --release --example right_finger_phase --example rescue_twochain_4ary
cargo build -q --example right_finger_phase --example rescue_twochain_4ary

# 1. Exhaustive + adversarial verification (release & debug-assert)
target/release/examples/right_finger_phase test
target/debug/examples/right_finger_phase test
target/release/examples/rescue_twochain_4ary test
target/debug/examples/rescue_twochain_4ary test

# 2. All 233 Wikidata blocks >= 65536 rows: byte-exactness + counters + interleaved timings
target/release/examples/right_finger_phase bench "$corpus" 1 65536 3 > "$d/wikidata_233_bench.jsonl"
target/release/examples/rescue_twochain_4ary bench "$corpus" 1 65536 3 > "$d/wikidata_233_rescue.jsonl"
