#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?scratch path prepared by diagonal/replay.sh}")
cd research/synthesis/turns
for m in height invert; do
    g++ -O3 -std=c++17 -mavx2 -mbmi2 -Wall -Wextra -Werror -I"$inc" "$m.cpp" -o "$w/turns-$m"
    "$w/turns-$m" "$w/blocks" >"$w/turns-$m.csv" 2>"$w/turns-$m.log"
    cmp "$m.csv" "$w/turns-$m.csv"
    cmp "$m.log" "$w/turns-$m.log"
    echo "passed $m"
done
"$w/turns-invert" forced >"$w/turns-forced.csv"
cmp forced.csv "$w/turns-forced.csv"
python3 stats.py height.csv invert.csv
