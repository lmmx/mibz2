#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?scratch from diagonal/replay.sh}")
cd research/synthesis/directions
g++ -O3 -mavx2 -mbmi2 -std=c++17 -I"$inc" -Wall -Wextra -Werror test.cpp -o "$w/directions"
b=$w/directions
"$b" 2>"$w/d-small.log"
"$b" forced >"$w/d-forced.csv" 2>"$w/d-forced.log"
"$b" "$w/blocks" >"$w/d-run.csv" 2>"$w/d-run.log"
"$b" pivot 2>"$w/d-psmall.log"
"$b" pivot forced >"$w/d-pforced.csv" 2>"$w/d-pforced.log"
"$b" pivot "$w/blocks" >"$w/d-pivot.csv" 2>"$w/d-pivot.log"
for f in small.log forced.csv forced.log run.csv run.log psmall.log pforced.csv pforced.log pivot.csv pivot.log; do
    cmp "$f" "$w/d-$f"
done
python3 totals.py run.csv pivot.csv
