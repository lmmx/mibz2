#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?scratch from diagonal/replay.sh}")
cd research/synthesis/junctions
for a in peel finish
do
  g++ -std=c++17 -O3 -mavx2 -mbmi2 -Wall -Wextra -Werror -I"$inc" "$a.cpp" -o "$w/$a"
  "$w/$a" "$w/blocks" >"$w/$a.csv" 2>"$w/$a.log"
  cmp "$a.csv" "$w/$a.csv"
  cmp "$a.log" "$w/$a.log"
done
python3 totals.py
python3 outcomes.py
