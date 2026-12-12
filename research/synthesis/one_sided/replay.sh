#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?scratch path prepared by diagonal/replay.sh}")
cd research/synthesis/one_sided
for model in direct oracle cover names descend meet ends; do
    g++ -O3 -std=c++17 -mpopcnt -mbmi2 -Wall -Wextra -Werror -I"$inc" "$model.cpp" -o "$w/one-$model"
    "$w/one-$model" "$w/blocks" >"$w/one-$model.csv" 2>"$w/one-$model.log"
    cmp "$model.csv" "$w/one-$model.csv"
    if test -f "$model.log"; then cmp "$model.log" "$w/one-$model.log"; fi
    echo "passed $model"
done
python3 summary.py
