#!/usr/bin/env bash
# From repository root. Arguments: window directory, optional reference source.
set -euo pipefail
p=$(cd "$(dirname "$0")" && pwd)
w=${1:?supply the 12 Wikidata windows directory}
c=${2:-"$p/../../open_walk_skip/closed_open.cpp"}
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
python3 -B "$p/alternating.py" | cmp - "$p/alternating.txt"
python3 -B "$p/run.py" tiny "$c" 2>"$tmp/tiny"
cmp "$tmp/tiny" "$p/tiny.txt"
cat "$tmp/tiny"
python3 -B "$p/run.py" "$w" "$c" >"$tmp/blocks.csv"
cmp "$tmp/blocks.csv" "$p/blocks.csv"
python3 -B "$p/summary.py" "$tmp/blocks.csv" >"$tmp/summary.csv" 2>"$tmp/packet.txt"
cmp "$tmp/summary.csv" "$p/summary.csv"
cmp "$tmp/packet.txt" "$p/packet.txt"
echo "Matched all five scalar and snapshot traces."
python3 -B "$p/forest/audit.py" "$w" "$c" >"$tmp/audit.csv"
cmp "$tmp/audit.csv" "$p/forest/audit.csv"
python3 -B "$p/forest/totals.py" <"$tmp/audit.csv" | cmp - "$p/forest/totals.csv"
echo "Matched the two complete delimiter replays and the discounted counts."
python3 -B "$p/forest/lanes.py" "$w" >"$tmp/lanes.csv"
cmp "$tmp/lanes.csv" "$p/forest/lanes.csv"
python3 -B "$p/forest/summarise.py" "$tmp/lanes.csv" | cmp - "$p/forest/ends.csv"
echo "Matched the compact forest and two-ended decoded reader."
