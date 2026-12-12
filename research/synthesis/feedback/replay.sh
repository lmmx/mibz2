#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
inc=../../../docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
scratch=${1:?absolute scratch};data=${2:?absolute fixtures}
mkdir -p "$scratch"
for s in census slices;do
  g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt -fopenmp "$s.cpp" -o "$scratch/$s"
done
export OMP_NUM_THREADS=${3:-3}
"$scratch/census" "$data/blocks"|cmp - runs.csv
"$scratch/slices" "$data/blocks"|cmp - width.csv
python3 summary.py runs.csv|diff -u summary.txt -
python3 widths.py width.csv|diff -u widths.txt -
