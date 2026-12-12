#!/bin/bash
set -eu
cd "$(dirname "$0")"
base=$(git rev-parse --show-toplevel)
inc=$base/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$1
for test in verify facts actual; do
    g++ -std=c++17 -O3 -mavx2 -mbmi2 -mpopcnt -Wall -Wextra -Werror -I"$inc" "$test.cpp" -o "$w/prune-$test"
done
"$w/prune-verify" >"$w/verify.txt"
"$w/prune-facts" "$w/blocks" >"$w/facts.txt"
"$w/prune-actual" "$w/blocks" >"$w/actual.csv"
for f in verify.txt facts.txt actual.csv; do cmp "$f" "$w/$f"; done
python3 report.py | diff report.txt -
