#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?scratch path prepared by diagonal/replay.sh}")
cd research/synthesis/frozen
for m in core width; do
    g++ -O3 -std=c++17 -mavx2 -mbmi2 -mpopcnt -Wall -Wextra -Werror -I"$inc" "$m.cpp" -o "$w/frozen-$m"
    "$w/frozen-$m" "$w/blocks" >"$w/frozen-$m.csv" 2>"$w/frozen-$m.log"
    cmp "$m.csv" "$w/frozen-$m.csv"
    cmp "$m.log" "$w/frozen-$m.log"
    echo "passed $m"
done
python3 summary.py
python3 width.py
