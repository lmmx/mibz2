#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?absolute fixture directory}
inc=$(git rev-parse --show-toplevel)/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
for n in tiny census render;do
    g++ -std=c++17 -O3 -mbmi2 -mavx2 -mpopcnt -Wall -Wextra -Werror -I"$inc" "$n.cpp" -o "$w/fibre-$n"
done
"$w/fibre-tiny" >"$w/fibre-tiny.txt"
cmp "$w/fibre-tiny.txt" tiny.txt
"$w/fibre-census" "$w/blocks" 4 8 12 -4 -8 -12 >"$w/fibre-count.csv"
cmp "$w/fibre-count.csv" census.csv
python3 count.py "$w/fibre-count.csv"
"$w/fibre-render" "$w/blocks" 4 8 12 >"$w/fibre-render.csv"
cmp "$w/fibre-render.csv" render.csv
python3 reduce.py "$w/fibre-render.csv"
