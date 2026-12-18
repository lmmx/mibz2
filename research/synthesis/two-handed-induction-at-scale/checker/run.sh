#!/bin/sh
# Regenerate data/blocks.jsonl (all 233 Wikidata Open blocks; counts are deterministic, the ns column is not)
# and data/summary.txt. From the repository root, after `bash bench/corpus.sh`:
#   sh research/synthesis/two-handed-induction-at-scale/checker/run.sh
set -eu
d=research/synthesis/two-handed-induction-at-scale
python3 "$d/checker/left_step_check.py" docs/journal/2026-12-08-routing-and-spelling > "$d/data/left_step_check.txt"
cp "$d/checker/two_handed.rs" examples/two_handed.rs
cargo build --release --example two_handed
./target/release/examples/two_handed corpora/wikidata.bz2 1 65536 > "$d/data/blocks.jsonl"
rm examples/two_handed.rs
python3 "$d/checker/summarise.py" "$d/data/blocks.jsonl" docs/journal/monodromy/2026-11-15-width-orders/closure_wikidata.jsonl > "$d/data/summary.txt"
