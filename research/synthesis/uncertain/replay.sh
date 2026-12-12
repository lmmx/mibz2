#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
base=$(git rev-parse --show-toplevel)
inc=$base/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$1
flags=(-O3 -Wall -Wextra -Werror -mbmi -mbmi2 -mavx2 -mlzcnt -mpopcnt -I"$inc" -std=c++17)
python3 search.py |diff slide.txt -
for id in tiny paired; do
    g++ "${flags[@]}" -fsanitize=address,undefined -fno-sanitize-recover=all "$id.cpp" -o "$w/un-$id"
    "$w/un-$id" | diff "$id.txt" -
done
for id in survey trial; do
    g++ "${flags[@]}" "$id.cpp" -o "$w/un-$id"
    "$w/un-$id" "$w/blocks" > "$w/un-$id.csv"
    cmp "$id.csv" "$w/un-$id.csv"
done
python3 survey.py |diff survey.txt -
python3 report.py |diff report.txt -
