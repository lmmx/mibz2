#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?scratch path prepared by diagonal/replay.sh}")
cd research/synthesis/nearest
for m in nearest; do
    g++ -O3 -std=c++17 -mavx2 -mbmi2 -mpopcnt -Wall -Wextra -Werror -I"$inc" "$m.cpp" -o "$w/nearest-$m"
    "$w/nearest-$m" "$w/blocks" >"$w/nearest-$m.csv" 2>"$w/nearest-$m.log"
    cmp "$m.csv" "$w/nearest-$m.csv"
    if [ -s "$w/nearest-$m.log" ]; then cmp "$m.log" "$w/nearest-$m.log"; fi
    echo "passed $m"
done
python3 totals.py
