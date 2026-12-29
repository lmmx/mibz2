#!/bin/bash
# Rebuild and rerun every check and measurement of this investigation. Run from anywhere.
set -euo pipefail
cd "$(dirname "$0")"
corpus=../../../corpora/wikidata.bz2
[ -f "$corpus" ] || { echo "build $corpus first: python3 bench/wikidata.py build ..." >&2; exit 1; }
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-/tmp/pgd-target}
cargo build --release --locked 2>/dev/null || cargo build --release
bin=$CARGO_TARGET_DIR/release/prefix-group-decoder
"$bin" small
"$bin" check "$corpus" > results/check.csv 2> results/check.txt
tail -3 results/check.txt
"$bin" phases "$corpus" > results/phases.txt
"$bin" time "$corpus" 11 > results/paired.csv 2> results/paired.txt
cat results/paired.txt
lean -DwarningAsError=true Fusion.lean && echo "Fusion.lean checked"
