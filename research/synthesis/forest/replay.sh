#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?scratch path prepared by diagonal/replay.sh}")
cd research/synthesis/forest
for m in forest marginal jump; do
    g++ -O3 -std=c++17 -mavx2 -mbmi2 -Wall -Wextra -Werror -I"$inc" "$m.cpp" -o "$w/grove-$m"
    "$w/grove-$m" "$w/blocks" >"$w/grove-$m.csv" 2>"$w/grove-$m.log"
    cmp "$m.csv" "$w/grove-$m.csv"
    cmp "$m.log" "$w/grove-$m.log"
    case "$m" in
        forest) f=forced ;;
        marginal) f=hard ;;
        jump) f=jumpforced ;;
    esac
    "$w/grove-$m" forced >"$w/grove-$f.csv" 2>/dev/null
    cmp "$f.csv" "$w/grove-$f.csv"
    echo "passed $m"
done
python3 total.py forest.csv marginal.csv jump.csv
