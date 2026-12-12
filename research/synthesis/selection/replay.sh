#!/bin/bash
set -eu
cd "$(dirname "$0")"
base=$(git rev-parse --show-toplevel)
inc=$base/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$1
for id in trial tiny; do
    options=()
    if [ "$id" = tiny ]; then options=(-fsanitize=undefined -fno-sanitize-recover=all); fi
    g++ -std=c++17 -O3 -mavx2 -mbmi2 -mpopcnt -Wall -Wextra -Werror -I"$inc" "${options[@]}" "$id.cpp" -o "$w/se-$id"
done
"$w/se-tiny" 2>"$w/first.txt" | diff tiny.txt -
cmp first.txt "$w/first.txt"
"$w/se-trial" "$w/blocks" >"$w/se.csv" 2>"$w/se.log"
cmp actual.csv "$w/se.csv"
diff <(head -5 aggregate.log) <(head -5 "$w/se.log")
python3 report.py | diff report.txt -
