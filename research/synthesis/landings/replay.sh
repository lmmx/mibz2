#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
w=$1
mkdir -p "$w"
inc=../../../docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
flags=(-std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt -fopenmp)
g++ "${flags[@]}" -O3 verify.cpp -o "$w/arrival"
OMP_NUM_THREADS=${3:-3} "$w/arrival" "$2/blocks" | cmp actual.csv -
g++ "${flags[@]}" -O1 -fsanitize=address,undefined -fno-omit-frame-pointer -fno-sanitize-recover=all verify.cpp -o "$w/arrival-safe"
OMP_NUM_THREADS=1 "$w/arrival-safe" "$2/blocks" 5 |cmp - <(head -21 actual.csv)
python3 total.py|diff -u totals.txt -
