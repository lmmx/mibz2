#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?scratch from diagonal/replay.sh}")
cd research/synthesis/chords
for x in test spectrum; do
    g++ -O3 -std=c++17 -I"$inc" -mbmi2 -mavx2 -Wall -Wextra -Werror "$x.cpp" -o "$w/chords-$x"
done
"$w/chords-test" 2>"$w/chord.log"
"$w/chords-test" chain >"$w/chord-chain.csv"
"$w/chords-test" rot >"$w/rot.csv"
"$w/chords-test" "$w/blocks" >"$w/chords.csv" 2>"$w/pinned.log"
"$w/chords-spectrum" 2>"$w/gap.log"
"$w/chords-spectrum" "$w/blocks" >"$w/spectrum.csv" 2>"$w/gap-pinned.log"
for f in chord.log chord-chain.csv rot.csv chords.csv pinned.log gap.log spectrum.csv gap-pinned.log; do
    cmp "$f" "$w/$f"
done
python3 totals.py
