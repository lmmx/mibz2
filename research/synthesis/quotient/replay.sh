#!/bin/bash
set -eu
cd "$(dirname "$0")"
base=$(git rev-parse --show-toplevel)
inc=$base/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$1
for id in census contexts suffix; do
    g++ -std=c++17 -O3 -mavx2 -mbmi2 -mpopcnt -Wall -Wextra -Werror -I"$inc" "$id.cpp" -o "$w/q-$id"
    "$w/q-$id" "$w/blocks" >"$w/q-$id.csv"
done
cmp states.csv "$w/q-census.csv"
python3 report.py | diff report.txt -
python3 summary.py "$w/q-contexts.csv" | diff contexts.txt -
python3 ratio.py "$w/q-suffix.csv" | diff ratio.txt -
