#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?scratch path prepared by diagonal/replay.sh}")
cd research/synthesis/insert
for m in ladder add; do
    g++ -O3 -std=c++17 -mavx2 -mbmi2 -mpopcnt -Wall -Wextra -Werror -I"$inc" "$m.cpp" -o "$w/insert-$m"
    "$w/insert-$m" "$w/blocks" >"$w/insert-$m.csv" 2>"$w/insert-$m.log"
    cmp "$m.csv" "$w/insert-$m.csv"
    if [ -s "$w/insert-$m.log" ]; then cmp "$m.log" "$w/insert-$m.log"; fi
    echo "passed $m"
done
python3 summarize.py
