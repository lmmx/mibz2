#!/usr/bin/env bash
set -eu
w=${1:?absolute path}
cd "$(dirname "$0")"
inc=$(git rev-parse --show-toplevel)/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
for name in census trial tiny interiors; do
  g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt "$name.cpp" -o "$w/rev-$name"
done
"$w/rev-census" "$w/blocks" >"$w/census-back.csv"
cmp census.csv "$w/census-back.csv"
"$w/rev-tiny" >"$w/cone-tiny.txt"
cmp tiny.txt "$w/cone-tiny.txt"
"$w/rev-trial" "$w/blocks" >"$w/cone.csv"
cmp full.csv "$w/cone.csv"
python3 stats.py "$w/cone.csv"
"$w/rev-interiors" "$w/blocks" >"$w/cone-interiors.csv"
cmp interior.csv "$w/cone-interiors.csv"
python3 part.py "$w/cone-interiors.csv"
