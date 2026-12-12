#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?absolute scratch};data=${2:?absolute fixtures}
inc=../../../docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
mkdir -p "$w"
g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt -fopenmp run.cpp -o "$w/pull"
OMP_NUM_THREADS=${3:-2} "$w/pull" "$data/blocks"|cmp - result.csv
python3 stats.py result.csv|diff -u totals.txt -
