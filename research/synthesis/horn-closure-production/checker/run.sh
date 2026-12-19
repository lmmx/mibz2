#!/bin/sh
# Reproduce data/: SRC is a directory holding the twelve windows w00.bin..w11.bin of bench/wikidata.json
# (bench-data branch, windows/wikidata-20261019); OUT receives the binary.
set -eu
here=$(cd "$(dirname "$0")" && pwd); SRC=$1; OUT=${2:-/tmp}
c++ -std=c++17 -O2 -Wall "$here/horn_closure_census.cpp" -o "$OUT/horn_closure_census"
python3 "$here/crosscheck_small.py" "$OUT/horn_closure_census"
(cd "$SRC/.." && "$OUT/horn_closure_census" "$(basename "$SRC")"/w*.bin) > "$here/../data/horn-wikidata.csv"
python3 "$here/summarise.py" "$here/../data/horn-wikidata.csv" > "$here/../data/summary.txt"
