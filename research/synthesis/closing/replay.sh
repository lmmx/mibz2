#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
inc=../../../docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
scratch=${1:?absolute scratch};data=${2:?absolute fixtures}
mkdir -p "$scratch"
g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt -fopenmp audit.cpp -o "$scratch/c-audit"
OMP_NUM_THREADS=${3:-3} "$scratch/c-audit" "$data/blocks"|cmp - proof.csv
python3 count.py proof.csv|diff -u totals.txt -
