#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?scratch path prepared by diagonal/replay.sh}")
cd research/synthesis/dilate
g++ -O3 -std=c++17 -mavx2 -mbmi2 -Wall -Wextra -Werror -I"$inc" lift.cpp -o "$w/dilate"
"$w/dilate" "$w/blocks" >"$w/dilate.csv" 2>"$w/dilate.log"
cmp lift.csv "$w/dilate.csv"
cmp lift.log "$w/dilate.log"
echo 'passed lift'
python3 totals.py
