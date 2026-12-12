#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?scratch path prepared by diagonal/replay.sh}")
cd research/synthesis/suffix
for m in sweep stack ranges order stair forced; do
    g++ -O3 -std=c++17 -mavx2 -mbmi2 -Wall -Wextra -Werror -I"$inc" "$m.cpp" -o "$w/suffix-$m"
    "$w/suffix-$m" "$w/blocks" >"$w/suffix-$m.csv" 2>"$w/suffix-$m.log"
    cmp "$m.csv" "$w/suffix-$m.csv"
    if [[ -f "$m.log" ]]; then cmp "$m.log" "$w/suffix-$m.log"; else test ! -s "$w/suffix-$m.log"; fi
    echo "passed $m"
done
python3 report.py
python3 cost.py
python3 pairs.py
