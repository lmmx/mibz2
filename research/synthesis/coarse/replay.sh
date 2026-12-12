#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?absolute scratch}
data=${2:?absolute fixtures}
if ! test -d "$w/g"; then bash ../couples/export.sh "$w" "$data"; fi
inc=../../../docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt audit.cpp -o "$w/coarse"
"$w/coarse" |diff -u tiny.txt -
"$w/coarse" "$data/blocks" "$w/g" > "$w/coarse.csv"
cmp "$w/coarse.csv" audit.csv
python3 counts.py "$w/coarse.csv" |diff -u total.txt -
