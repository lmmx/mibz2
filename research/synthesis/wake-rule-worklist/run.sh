#!/bin/sh
# Regenerate data/wikidata.jsonl and data/summary.txt from the repository root:
#   sh research/synthesis/wake-rule-worklist/run.sh [SHARDS]
# Needs corpora/wikidata.bz2 (SHA-256 82f65ace...; `python3 bench/wikidata.py build`, see
# bench/wikidata.json) and leaves examples/geo.rs behind (not part of the crate's examples).
set -eu
d=research/synthesis/wake-rule-worklist
k=${1:-4}
cp "$d/wake_orders.rs.txt" examples/geo.rs
cargo build -q --release --example geo
tmp=$(mktemp -d)
i=0
while [ "$i" -lt "$k" ]; do
  target/release/examples/geo corpora/wikidata.bz2 1 65536 0,1,20,21,30,31 "$i" "$k" 1 > "$tmp/s$i.jsonl" &
  i=$((i + 1))
done
wait
cat "$tmp"/s*.jsonl | python3 -c 'import sys,json; rows=sorted((json.loads(l) for l in sys.stdin), key=lambda d: d["block"]); sys.stdout.write("".join(json.dumps(r, separators=(",", ":")) + "\n" for r in rows))' > "$d/data/wikidata.jsonl"
python3 "$d/summarise.py" "$d/data/wikidata.jsonl" > "$d/data/summary.txt"
rm -r "$tmp"
