#!/bin/sh
# Regenerate data/ from the pinned corpus. Usage: sh run.sh WIKIDATA_BZ2 WORK_DIR
# WIKIDATA_BZ2 must have SHA-256 82f65ace...c29915 (bench/wikidata.json; built by
# `python3 bench/wikidata.py build` from the bench-data branch's windows).
set -eu
here=$(cd "$(dirname "$0")" && pwd); root=$(cd "$here/../../.." && pwd)
corpus=$1; work=$2; mkdir -p "$work"
cp "$here/census.rs" "$root/examples/t9_census.rs"
(cd "$root" && cargo run --release --example t9_census -- "$corpus" > "$work/census.jsonl")
rm "$root/examples/t9_census.rs"
python3 "$here/summarise.py" "$work/census.jsonl" \
  "$root/docs/journal/monodromy/2026-11-15-width-orders/wikidata.jsonl" > "$work/summary.txt"
gzip -9n -c "$work/census.jsonl" > "$work/census.jsonl.gz"
