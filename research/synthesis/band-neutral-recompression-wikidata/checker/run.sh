#!/bin/sh
# sh checker/run.sh WINDOWS_DIR WORK_DIR   (WINDOWS_DIR = bench-data:windows/wikidata-20261019)
# Regenerates data/ (per-block tables, summary, full-policy traces) and prints the sha256 of every arm's raw output.
set -eu
here=$(cd "$(dirname "$0")" && pwd); repo=$(cd "$here/../../../.." && pwd); W=$1; O=$2
mkdir -p "$O"
python3 -I "$repo/docs/journal/2026-12-05-algebra-of-computational-structures/assembly-checks/assembly_open_prepare.py" "$W" "$O/blocks"
c++ -O2 -std=c++17 "$repo/research/synthesis/interval-cut-position-census/checker/prep.cpp" -o "$O/prep"
"$O/prep" "$O/cols" "$O"/blocks/*.block
c++ -O2 -std=c++17 "$here/neutral.cpp" -o "$O/neutral"
python3 "$here/reference.py" "$repo/docs/journal/2026-12-08-routing-and-spelling" "$O/neutral" "$O/ref" > "$here/../data/c1.txt"
ls "$O"/cols/train/*.L "$O"/cols/heldout/*.L | sort -V > "$O/list.txt"
for arm in "itin c1" "itin full" "height c1"; do
  set -- $arm
  (cd "$O" && sed "s#^$O/##" list.txt | xargs -P"$(nproc)" -n1 ./neutral "$1" "$2" 100000 | sort > "$1_$2.jsonl")
  sha256sum "$O/$1_$2.jsonl"
  python3 - "$O/$1_$2.jsonl" > "$here/../data/blocks_$1_$2.tsv" <<'PY'
import json, sys
k = ["input","n","r","d0","r2m1","R","block_rounds","pair_rounds","fallback","capped","max_d","sum_d","rounds_above_d0","prods","power_prods","cell_prods","min_mu","median_mu","min_removed_frac"]
print("\t".join(k))
for l in open(sys.argv[1]):
    b = json.loads(l); print("\t".join(str(b[x]) for x in k))
PY
done
cp "$O/itin_full.jsonl" "$here/../data/traces_itin_full.jsonl"
python3 "$here/summarise.py" "$repo/docs/journal/monodromy/2026-11-15-width-orders/closure_wikidata.jsonl" "$O/itin_c1.jsonl" "$O/itin_full.jsonl" "$O/height_c1.jsonl" | sed "s#$O/##" > "$here/../data/summary.txt"
cd "$O" && python3 "$here/tail.py" itin_c1.jsonl itin_full.jsonl height_c1.jsonl >> "$here/../data/summary.txt"
