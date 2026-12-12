#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?absolute scratch};data=${2:?absolute fixtures}
mkdir -p "$w"
inc=../../../docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
for f in prove example census payload;do
    g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt "$f.cpp" -o "$w/cc_$f"
done
"$w/cc_prove" |diff -u proof.txt -
"$w/cc_example" |diff -u tiny.txt -
"$w/cc_census" "$data/blocks"|cmp - census.csv
python3 census.py census.csv|diff -u census.txt -
"$w/cc_payload" "$data/blocks"|diff -u payload.txt -
