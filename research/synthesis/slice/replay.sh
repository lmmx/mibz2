#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?scratch path prepared by diagonal/replay.sh}")
cd research/synthesis/slice
g++ -O3 -std=c++17 -mavx2 -mbmi2 -Wall -Wextra -Werror -I"$inc" tile.cpp -o "$w/slices"
"$w/slices" "$w/blocks" >"$w/slices.csv" 2>"$w/slices.log"
cmp tile.csv "$w/slices.csv"
cmp tile.log "$w/slices.log"
echo 'passed slice'
python3 report.py
