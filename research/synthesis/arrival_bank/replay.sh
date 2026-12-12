#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?absolute scratch};data=${2:?absolute fixtures}
inc=../../../docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
mkdir -p "$w"
export OMP_NUM_THREADS=${3:-3}
for c in check balance actual;do
  g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt -fopenmp "$c.cpp" -o "$w/shared-$c"
  out=$c; if [[ $c == check ]];then out=census;fi
  "$w/shared-$c" "$data/blocks"|cmp - "$out.csv"
done
python3 stats.py census.csv|diff -u stats.txt -
python3 score.py balance.csv|diff -u balance.txt -
python3 receipt.py actual.csv|diff -u receipt.txt -
bash ../pull/replay.sh "$w" "$data" "$OMP_NUM_THREADS"
