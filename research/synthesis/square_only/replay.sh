#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?absolute scratch};data=${2:?absolute fixtures}
if ! test -d "$w/g"; then bash ../couples/export.sh "$w" "$data"; fi
inc=../../../docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
for f in test audit powers;do
    g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt "$f.cpp" -o "$w/sq_$f"
done
"$w/sq_test"|diff -u tiny.txt -
"$w/sq_audit" "$data/blocks" "$w/g"|cmp - actual.csv
python3 score.py actual.csv|diff -u results.txt -
"$w/sq_powers" "$data/blocks" "$w/g"|cmp - powers.csv
python3 powers.py powers.csv|diff -u power.txt -
