#!/usr/bin/env bash
set -euo pipefail

# Reproduces all exhaustive small-column, adversarial, and 233-block Wikidata checks,
# operation counts, and paired timings for grothendieckian-synthesis--cells-refining-segment-phase.
#
# Prerequisite: corpora/windows/w00.bin..w11.bin extracted from origin/bench-data
# (windows/wikidata-20261019/, SHA-256 verified against bench/wikidata.json).

ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
DIR="$ROOT/research/synthesis/cells-refining-segment-phase"
BIN="$DIR/harness/target/release/cells-refining-segment-phase"
WINDOWS="${1:-$ROOT/corpora/windows}"
ROUNDS="${2:-5}"

RUSTUP_AUTO_INSTALL=0 cargo build --release --manifest-path "$DIR/harness/Cargo.toml"
mkdir -p "$DIR/data"

"$BIN" verify-small | tee "$DIR/data/verify-small.txt"
"$BIN" wikidata "$WINDOWS" "$ROUNDS" "$DIR/data/wikidata_blocks.jsonl" | tee "$DIR/data/wikidata-summary.txt"
