#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
inc=../../../docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=${1:?scratch};d=${2:?fixtures}
mkdir -p "$w"
flags=(-O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt -fopenmp)
g++ "${flags[@]}" trial.cpp -o "$w/concurrent"
OMP_NUM_THREADS=${3:-3} "$w/concurrent" "$d/blocks" |cmp - trial.csv
python3 rates.py trial.csv |diff -u totals.txt -
g++ "${flags[@]}" -O1 -fsanitize=address,undefined -fno-omit-frame-pointer trial.cpp -o "$w/concurrent-safe"
OMP_NUM_THREADS=1 "$w/concurrent-safe" "$d/blocks" 5|cmp - <(head -46 trial.csv)
