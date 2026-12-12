#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?absolute scratch}
data=${2:?absolute fixtures}
if ! test -d "$w/g"; then bash ../couples/export.sh "$w" "$data"; fi
inc=../../../docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
cc=(g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt)
"${cc[@]}" -DSYNTH verify.cpp -o "$w/table_synth"
"$w/table_synth"|diff -u tiny.txt -
"${cc[@]}" verify.cpp -o "$w/table_verify"
"$w/table_verify" "$data/blocks" "$w/g" >"$w/tbl.csv"
cmp audit.csv "$w/tbl.csv"
python3 score.py "$w/tbl.csv"|diff -u totals.txt -
"${cc[@]}" price.cpp -o "$w/table_price"
taskset -c "${CPU:-2}" "$w/table_price" "$data/blocks" "$w/g" > "$w/table_price.csv"
python3 price.py "$w/table_price.csv"
