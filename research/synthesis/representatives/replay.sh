#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?absolute scratch}
data=${2:?absolute data directory}
v=${3:-$w/validation}
bash build.sh "$w" "$v" test inspect price
"$w/inspect_verify" "$data/wiki.bz2" > "$w/width.txt"
cmp width.txt "$w/width.txt"
for b in test_verify test;do
    "$w/$b" "$data/wiki.bz2" "$data/gold" >"$w/verified.txt"
    cmp verified.txt "$w/verified.txt"
done
python3 price.py price.csv >"$w/prices.txt"
cmp prices.txt "$w/prices.txt"
