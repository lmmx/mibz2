#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?scratch path prepared by diagonal/replay.sh}")
cd research/synthesis/levels
for m in run; do
    g++ -O3 -std=c++17 -mavx2 -mbmi2 -mpopcnt -Wall -Wextra -Werror -I"$inc" "$m.cpp" -o "$w/levels-$m"
    "$w/levels-$m" "$w/blocks" >"$w/levels-$m.csv" 2>"$w/levels-$m.log"
    cmp "$m.csv" "$w/levels-$m.csv"
    if [ -s "$w/levels-$m.log" ]; then cmp "$m.log" "$w/levels-$m.log"; fi
    echo "passed $m"
done
python3 summary.py
