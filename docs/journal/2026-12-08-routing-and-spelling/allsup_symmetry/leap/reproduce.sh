#!/usr/bin/env bash
# From the repository root: bash .../leap/reproduce.sh /path/to/windows
set -euo pipefail
windows=${1:?supply the directory containing w00.bin through w11.bin}
b=docs/journal/2026-12-08-routing-and-spelling
d="$b/allsup_symmetry/reread"
p="$b/allsup_symmetry/leap"
t="$(mktemp -d)"
trap 'rm -rf "$t"' EXIT
mkdir -p "$t/joint" "$t/ordinal" "$t/forest"
python3 -B "$p/joint/prepare.py" "$t/gen"
python3 -B "$p/valleys.py" "$t/gen"
cc=(g++ -std=c++17 -O3 -I"$t/gen" -I"$d" -I"$p" -I"$b/open_walk_skip" -I"$b/bwt_surface_and_output_cuts/grammar")
"${cc[@]}" "$p/valleys.cpp" -o "$t/v"
"$t/v" "$windows"/w??.bin > "$t/sweep.csv"
python3 -B "$p/reduce.py" "$t/sweep.csv" > "$t/summary.csv"
cmp "$p/sweep.csv" "$t/sweep.csv"
cmp "$p/summary.csv" "$t/summary.csv"
echo "Sweep and controls matched."
"${cc[@]}" "$p/forest/check.cpp" -o "$t/check"
"$t/check" | tee "$t/forest/check.txt"
cmp "$p/forest/check.txt" "$t/forest/check.txt"
"${cc[@]}" "$p/forest/forest.cpp" -o "$t/f"
"$t/f" "$windows"/w??.bin > "$t/forest/forest.csv"
python3 -B "$p/forest/summary.py" "$t/forest/forest.csv" > "$t/forest/summary.csv"
cmp "$p/forest/forest.csv" "$t/forest/forest.csv"
cmp "$p/forest/summary.csv" "$t/forest/summary.csv"
echo "Both delimiters matched."
"${cc[@]}" "$p/joint/ready.cpp" -o "$t/j"
"$t/j" "$windows"/w??.bin > "$t/raw.csv"
python3 -B "$p/joint/reduce.py" "$t/raw.csv" "$t/joint"
"${cc[@]}" "$p/ordinal/ordinal.cpp" -o "$t/o"
"$t/o" "$windows"/w??.bin > "$t/ordinal/blocks.csv"
python3 -B "$p/ordinal/sum.py" "$t/ordinal/blocks.csv" "$d/blocks.csv" > "$t/ordinal/summary.csv"
for arm in joint ordinal; do
    for f in blocks summary; do cmp "$p/$arm/$f.csv" "$t/$arm/$f.csv"; done
done
echo "Literal and byte-class controls matched."
