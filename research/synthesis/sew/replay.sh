#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?scratch path prepared by diagonal/replay.sh}")
cd research/synthesis/sew
for m in scan loose rise; do
    g++ -O3 -std=c++17 -mavx2 -mbmi2 -Wall -Wextra -Werror -I"$inc" "$m.cpp" -o "$w/sew-$m"
    "$w/sew-$m" "$w/blocks" >"$w/sew-$m.csv" 2>"$w/sew-$m.log"
    cmp "$m.csv" "$w/sew-$m.csv"
    cmp "$m.log" "$w/sew-$m.log"
    echo "passed $m"
done
python3 report.py scan.csv loose.csv rise.csv
