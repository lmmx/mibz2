#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?absolute scratch}
data=${2:?absolute fixtures}
if ! test -d "$w/g"; then bash ../couples/export.sh "$w" "$data"; fi
inc=../../../docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
for f in small audit price;do
    g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt "$f.cpp" -o "$w/swap_$f"
done
"$w/swap_small" |diff -u tiny.txt -
"$w/swap_audit" "$data/blocks" "$w/g" "$w/horizons.csv" > "$w/choices.csv"
for f in choices horizons;do cmp "$w/$f.csv" "$f.csv";done
python3 sum.py "$w/choices.csv" "$w/horizons.csv" |diff -u coverage.txt -
taskset -c "${CPU:-2}" "$w/swap_price" "$data/blocks" "$w/g" > "$w/swap_price.csv"
python3 price.py "$w/swap_price.csv"
