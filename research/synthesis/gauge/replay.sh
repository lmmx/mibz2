#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?fixture scratch directory from diagonal/replay.sh}")
cd research/synthesis/gauge
for src in test circle independent; do
    g++ -O3 -std=c++17 -I"$inc" -mavx2 -mbmi2 -Wall -Wextra -Werror "$src.cpp" -o "$w/gauge-$src"
done
"$w/gauge-independent" >"$w/small-enum.log"
"$w/gauge-circle" 2>"$w/circ.log"
"$w/gauge-circle" "$w/blocks" >"$w/circ.csv" 2>"$w/circ-pin.log"
"$w/gauge-test" 2>"$w/gauge-small.log"
"$w/gauge-test" forced >"$w/gauge-forced.csv" 2>"$w/gauge-forced.log"
"$w/gauge-test" "$w/blocks" >"$w/gauge-run.csv" 2>"$w/gauge-pinned.log"
for x in small-enum.log circ.log circ.csv circ-pin.log; do cmp "$x" "$w/$x"; done
for x in small.log forced.csv forced.log run.csv pinned.log; do cmp "$x" "$w/gauge-$x"; done
python3 totals.py
