#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?scratch path prepared by diagonal/replay.sh}")
cd research/synthesis/recency
for model in local erase action tiles; do
    g++ -O3 -std=c++17 -mavx2 -mbmi2 -Wall -Wextra -Werror -I"$inc" "$model.cpp" -o "$w/rec-$model"
    "$w/rec-$model" "$w/blocks" >"$w/rec-$model.csv" 2>"$w/rec-$model.log"
    cmp "$model.csv" "$w/rec-$model.csv"
    cmp "$model.log" "$w/rec-$model.log"
    echo "passed $model"
done
for p in report.py erase_report.py action_report.py tiles_report.py; do python3 "$p"; done
