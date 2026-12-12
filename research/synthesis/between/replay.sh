#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?absolute scratch}
data=${2:?absolute fixtures}
if ! test -d "$w/g"; then bash ../couples/export.sh "$w" "$data"; fi
inc=../../../docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
for f in probe verify price;do
    g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt "$f.cpp" -o "$w/between_$f"
done
"$w/between_probe" "$data/blocks" "$w/g" |diff -u shape.txt -
"$w/between_verify" "$data/blocks" "$w/g" |diff -u check.txt -
taskset -c "${CPU:-2}" "$w/between_price" "$data/blocks" "$w/g" > "$w/between_price.csv"
python3 price.py "$w/between_price.csv"
