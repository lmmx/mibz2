#!/bin/bash
set -eu
cd "$(dirname "$0")"
base=$(git rev-parse --show-toplevel)
inc=$base/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$1
for id in trial tiny rank; do
    options=()
    if [ "$id" = tiny ]; then options=(-fsanitize=undefined -fno-sanitize-recover=all); fi
    g++ -std=c++17 -O3 -mavx2 -mbmi2 -mpopcnt -Wall -Wextra -Werror -I"$inc" "${options[@]}" "$id.cpp" -o "$w/tc-$id"
done
"$w/tc-tiny" "$w/blocks" | diff tiny.txt -
for id in trial rank; do "$w/tc-$id" "$w/blocks" >"$w/tc-$id.csv"; done
cmp actual.csv "$w/tc-trial.csv"
cmp rank.csv "$w/tc-rank.csv"
python3 report.py | diff report.txt -
python3 rank.py | diff rank.txt -
