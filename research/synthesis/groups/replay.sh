#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?scratch from diagonal/replay.sh}")
cd research/synthesis/groups
for x in check measure forest; do
    g++ -O3 -mavx2 -mbmi2 -mpopcnt -std=c++17 -I"$inc" -Wall -Wextra -Werror "$x.cpp" -o "$w/groups-$x"
    if [[ $x == check ]]; then
        "$w/groups-$x" 2>"$w/gr-check.log"
        "$w/groups-$x" "$w/blocks" 2>"$w/gr-cases.log"
        for f in check.log cases.log; do cmp "$f" "$w/gr-$f"; done
    else
        "$w/groups-$x" "$w/blocks" >"$w/gr-$x.csv"
        cmp "$x.csv" "$w/gr-$x.csv"
    fi
done
python3 totals.py
python3 fsum.py
