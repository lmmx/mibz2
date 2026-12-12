#!/bin/bash
set -eu
cd "$(dirname "$0")"
base=$(git rev-parse --show-toplevel)
inc=$base/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$1
f=$w/vis
mkdir -p "$f"
for id in trial tiny census paths; do
    options=()
    if [ "$id" = tiny ]; then options=(-fsanitize=undefined -fno-sanitize-recover=all); fi
    g++ -std=c++17 -O3 -mavx2 -mbmi2 -mpopcnt -Wall -Wextra -Werror -I"$inc" "${options[@]}" "$id.cpp" -o "$f/$id"
done
"$f/tiny" | diff tiny.txt -
"$f/census" "$w/blocks" >"$f/census.csv"
"$f/paths" "$w/blocks" "$f" >"$f/paths.csv"
cmp census.csv "$f/census.csv"
cmp paths.csv "$f/paths.csv"
export OPENBLAS_NUM_THREADS=1 PYTHONDONTWRITEBYTECODE=1
for x in linear certify check; do python3 "$x.py" "$f" >"$f/$x.csv"; done
"$f/trial" "$w/blocks" "$f" >"$f/actual.csv"
# Ties between optimal covers and proof trees can change with SciPy.
diff <(cut -d, -f1-3 actual.csv) <(cut -d, -f1-3 "$f/actual.csv")
diff <(cut -d, -f1-2 verified.csv) <(cut -d, -f1-2 "$f/check.csv")
python3 report.py | diff report.txt -
