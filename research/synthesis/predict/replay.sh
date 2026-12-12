#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?scratch path prepared by diagonal/replay.sh}")
cd research/synthesis/predict
for m in stats shield local cut; do
    g++ -O3 -std=c++17 -mavx2 -mbmi2 -Wall -Wextra -Werror -I"$inc" "$m.cpp" -o "$w/predict-$m"
    "$w/predict-$m" "$w/blocks" >"$w/predict-$m.csv" 2>"$w/predict-$m.log"
    cmp "$m.csv" "$w/predict-$m.csv"
    cmp "$m.log" "$w/predict-$m.log"
    echo "passed $m"
done
python3 summary.py
python3 sequence.py
python3 price.py
python3 quality.py
