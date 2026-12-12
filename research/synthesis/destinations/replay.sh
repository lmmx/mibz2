#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?existing fixture directory}")
t=$w/research/foundations/two-stacks
git archive 326bdb12618d252330d3ecc4d7080ab5060f3c8b research/foundations/two-stacks | tar -xf - -C "$w"
cd research/synthesis/destinations
python3 adapt.py "$t"
for x in random check;do
    g++ -std=c++17 -O3 -mavx2 -mbmi2 -mpopcnt -Wall -Wextra -Werror -I"$inc" -I"$t" "$x.cpp" -o "$w/ad-$x"
done
"$w/ad-random" >"$w/random.log"
"$w/ad-check" >"$w/synthetic.csv" 2>"$w/small.log"
"$w/ad-check" "$w/blocks" >"$w/cases.csv"
python3 aggregate.py "$w/cases.csv" >"$w/totals.csv"
for f in random.log synthetic.csv small.log cases.csv totals.csv;do cmp "$f" "$w/$f";done
