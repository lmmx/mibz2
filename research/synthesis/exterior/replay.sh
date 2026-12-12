#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?scratch path prepared by diagonal/replay.sh}")
cd research/synthesis/exterior
for m in band same; do
    g++ -O3 -std=c++17 -mavx2 -mbmi2 -mpopcnt -Wall -Wextra -Werror -I"$inc" "$m.cpp" -o "$w/exterior-$m"
    "$w/exterior-$m" "$w/blocks" >"$w/exterior-$m.csv" 2>"$w/exterior-$m.log"
    cmp "$m.csv" "$w/exterior-$m.csv"
    cmp "$m.log" "$w/exterior-$m.log"
    echo "passed $m"
done
python3 show.py
