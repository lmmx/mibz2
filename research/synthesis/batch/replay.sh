#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?scratch path prepared by diagonal/replay.sh}")
cd research/synthesis/batch
for m in chain; do
    g++ -O3 -std=c++17 -mavx2 -mbmi2 -mpopcnt -Wall -Wextra -Werror -I"$inc" "$m.cpp" -o "$w/batch-$m"
    "$w/batch-$m" "$w/blocks" >"$w/batch-$m.csv" 2>"$w/batch-$m.log"
    cmp "$m.csv" "$w/batch-$m.csv"
    if [ -s "$w/batch-$m.log" ]; then cmp "$m.log" "$w/batch-$m.log"; fi
    echo "passed $m"
done
python3 summary.py
