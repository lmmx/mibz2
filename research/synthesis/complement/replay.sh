#!/bin/bash
set -eu
cd "$(dirname "$0")"
base=$(git rev-parse --show-toplevel)
inc=$base/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$1
for id in trial read tiny; do
    options=()
    if [ "$id" = tiny ]; then options=(-fsanitize=undefined -fno-sanitize-recover=all); fi
    g++ -std=c++17 -O3 -mavx2 -mbmi2 -mpopcnt -Wall -Wextra -Werror -I"$inc" "${options[@]}" "$id.cpp" -o "$w/cp-$id"
done
"$w/cp-tiny" | diff tiny.txt -
"$w/cp-trial" "$w/blocks" >"$w/cp-trial.csv"
"$w/cp-read" "$w/blocks" >"$w/cp-read.csv"
cmp actual.csv "$w/cp-trial.csv"
cmp read.csv "$w/cp-read.csv"
python3 report.py | diff report.txt -
python3 summarise.py | diff read.txt -
