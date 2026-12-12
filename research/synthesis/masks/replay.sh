#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?scratch from diagonal/replay.sh}")
cd research/synthesis/masks
for x in run fringe finish; do
    opts=()
    if [[ $x == fringe ]]; then opts=(-DFRINGE); fi
    sourcefile=run.cpp
    if [[ $x == finish ]]; then sourcefile=finish.cpp; fi
    g++ -O3 -mavx2 -mbmi2 -mpopcnt -std=c++17 -I"$inc" -Wall -Wextra -Werror "${opts[@]}" "$sourcefile" -o "$w/mask-$x"
    small="$x-small.log"
    if [[ $x == run ]]; then small=synthetic.log; fi
    "$w/mask-$x" 2>"$w/mask-$small"
    cmp "$small" "$w/mask-$small"
    "$w/mask-$x" "$w/blocks" >"$w/mask-$x.csv" 2>"$w/mask-$x.log"
    for f in "$x.csv" "$x.log"; do cmp "$f" "$w/mask-$f"; done
done
"$w/mask-finish" forced >"$w/mask-forced.csv" 2>"$w/mask-forced.log"
for f in forced.csv forced.log; do cmp "$f" "$w/mask-$f"; done
python3 totals.py
python3 summary.py
