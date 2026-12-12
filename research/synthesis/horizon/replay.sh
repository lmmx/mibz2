#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?prepared fixture directory}")
cd research/synthesis/horizon
for x in probe twin prove;do
    g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt "$x.cpp" -o "$w/hor-$x"
done
"$w/hor-twin" "$w" >/dev/null
for y in "$w"/rot299969 "$w"/rot299977;do
    bzip2 -9c "$y" >"$y.bz2"
    bzip2 -dc "$y.bz2" >"$y.check"
done
"$w/hor-twin" "$w" check >"$w/twin.log"
"$w/hor-probe" "$w/blocks" >"$w/first.csv"
python3 aggregate.py "$w/first.csv" >"$w/totals.csv"
"$w/hor-prove" >"$w/proof.log"
"$w/hor-prove" "$w/blocks" >"$w/forest.csv"
python3 stats.py "$w/forest.csv" >"$w/geometry.csv"
for x in twin.log first.csv totals.csv proof.log forest.csv geometry.csv;do cmp "$w/$x" "$x";done
