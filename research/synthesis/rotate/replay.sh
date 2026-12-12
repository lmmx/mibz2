#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?absolute scratch}
data=${2:?absolute fixtures}
if [ ! -f "$w/target/floor/reorder.bin" ]; then bash inputs.sh "$w" "$data";fi
f=$w/research/inverse-floor
d=$w/research/composition-probes/rank-issue-lead
v=$w/rot
mkdir -p "$v"
(cd "$f"; grep reorder.bin reorder.log|sha256sum -c -)
python3 adapt.py "$d" "$v"
flags=(-O3 -std=c++20 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt -I"$f" -I"$d" -I"$v")
for x in tiny physical complete;do g++ "${flags[@]}" "$x.cpp" -o "$v/$x";done
"$v/tiny"|diff -u tiny.txt -
"$v/physical" "$w/target/floor/reorder.bin"|cmp - trace.csv
python3 evaluate.py trace.csv|diff -u results.txt -
"$v/complete" "$w/target/floor/reorder.bin"|diff -u complete.txt -
