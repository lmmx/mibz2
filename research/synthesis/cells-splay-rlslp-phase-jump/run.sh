#!/bin/sh
# Regenerate all verification outputs and 233-block Wikidata ledger from repository root:
#   sh research/synthesis/cells-splay-rlslp-phase-jump/run.sh [PATH_TO_WIKIDATA_BZ2]
# Default corpus path: corpora/wikidata.bz2 (SHA-256 82f65ace...; see bench/wikidata.json).
set -eu
d=research/synthesis/cells-splay-rlslp-phase-jump
corpus=${1:-corpora/wikidata.bz2}
tmp_target=$(mktemp -d)
trap 'rm -rf "$tmp_target"' EXIT

mkdir -p "$d/data"
cargo build -q --release --manifest-path "$d/Cargo.toml" --target-dir "$tmp_target"
bin="$tmp_target/release/cells-splay-rlslp-phase-jump"

"$bin" verify-exhaustive > "$d/data/exhaustive.txt"
"$bin" verify-witnesses > "$d/data/witnesses.txt"
if [ -f "$corpus" ]; then
  "$bin" wikidata "$corpus" --jsonl "$d/data/wikidata.jsonl" > "$d/data/wikidata_summary.txt"
  python3 "$d/summarise.py" "$d/data/wikidata.jsonl" > "$d/data/breakdown.txt"
fi
(cd "$d/data" && sha256sum exhaustive.txt witnesses.txt wikidata.jsonl wikidata_summary.txt breakdown.txt > SHA256SUMS 2>/dev/null || true)
