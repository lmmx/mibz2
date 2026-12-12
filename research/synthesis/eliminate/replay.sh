#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
inc=../../../docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=${1:?absolute scratch};data=${2:?absolute fixtures}
mkdir -p "$w"
for c in costs verify;do
 g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt -fopenmp "$c.cpp" -o "$w/elim-$c"
 OMP_NUM_THREADS=${3:-3} "$w/elim-$c" "$data/blocks"|cmp - "$c.csv"
done
python3 summary.py costs.csv|diff -u cost.txt -
python3 check.py verify.csv|diff -u identity.txt -
