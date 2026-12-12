#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?prepared fixtures}")
cd research/synthesis/bank
for x in probe real; do
    g++ -std=c++17 -O3 -mavx2 -mbmi2 -mpopcnt -Wall -Wextra -Werror -I"$inc" "$x.cpp" -o "$w/bank-$x"
done
"$w/bank-probe" >"$w/probe.log"
"$w/bank-real" >"$w/force.csv"
"$w/bank-real" "$w/blocks" >"$w/real.csv"
for f in probe.log force.csv real.csv;do cmp "$f" "$w/$f";done
python3 total.py "$w/real.csv"
