#!/usr/bin/env bash
# From anywhere. Arguments: the 12 pinned Wikidata windows directory, a scratch directory.
# Times are machine dependent; the checks (bytes, FNV hash of the prototype's output, CRC) are not.
set -euo pipefail
p=$(cd "$(dirname "$0")" && pwd)
w=${1:?windows directory}; s=${2:?scratch directory}
mkdir -p "$s"
python3 -B "$p/dump.py" "$w" "$s"
g++ -std=c++17 -O2 -DNDEBUG -march=x86-64-v2 "$p/bench.cpp" -o "$s/bench"
"$s/bench" "$s/blocks-58.bin" 7 > "$s/colon.csv"
"$s/bench" "$s/blocks-44.bin" 7 > "$s/comma.csv"
python3 "$p/summarise.py" "$s/colon.csv" 15141602
python3 "$p/summarise.py" "$s/comma.csv" 15141602
if command -v valgrind >/dev/null; then
  for a in none wire1 wire1,one_f wire2,two_f wire3,two_g s16; do
    ONLY_ARM=$a valgrind --tool=callgrind --callgrind-out-file="$s/cg.$a" "$s/bench" "$s/blocks-58.bin" 1 >/dev/null 2>"$s/cg.$a.log"
    echo "$a $(grep -o 'Collected : [0-9]*' "$s/cg.$a.log")"
  done
fi
