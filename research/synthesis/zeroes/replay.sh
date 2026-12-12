#!/bin/bash
set -eu
cd "$(dirname "$0")"
base=$(git rev-parse --show-toplevel)
inc=$base/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$1
for id in trial tiny; do
    options=()
    if [ "$id" = tiny ]; then options=(-fsanitize=undefined -fno-sanitize-recover=all); fi
    g++ -std=c++17 -O3 -mavx2 -mbmi2 -mpopcnt -Wall -Wextra -Werror -I"$inc" "${options[@]}" "$id.cpp" -o "$w/z-$id"
done
"$w/z-tiny" "$w/blocks" | diff tiny.txt -
"$w/z-trial" "$w/blocks" >"$w/z.csv"
cmp actual.csv "$w/z.csv"
python3 report.py | diff report.txt -
