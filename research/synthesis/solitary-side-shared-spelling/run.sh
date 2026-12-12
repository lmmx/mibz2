#!/usr/bin/env bash
set -euo pipefail

# Reproduces all exhaustive small-column, heterogeneous-splice, 13e405de obstruction,
# and 233-block Wikidata (FIFO + LIFO) receipts for
# grothendieckian-synthesis--solitary-side-shared-spelling.
#
# Prerequisite: corpora/windows/w00.bin..w11.bin extracted from origin/bench-data
# (windows/wikidata-20261019/, SHA-256 verified against bench/wikidata.json).

ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
DIR="$ROOT/research/synthesis/solitary-side-shared-spelling"
TGT="${2:-$DIR/harness/target}"
BIN="$TGT/release/solitary-side-shared-spelling"
WINDOWS="${1:-$ROOT/corpora/windows}"

RUSTUP_AUTO_INSTALL=0 cargo build --release --manifest-path "$DIR/harness/Cargo.toml" --target-dir "$TGT"
mkdir -p "$DIR/data"

"$BIN" verify-small | tee "$DIR/data/verify-small.txt"
"$BIN" obstruction | tee "$DIR/data/obstruction.txt"
"$BIN" wikidata "$WINDOWS" fifo | tee "$DIR/data/wikidata-fifo.txt"
"$BIN" wikidata "$WINDOWS" lifo | tee "$DIR/data/wikidata-lifo.txt"
