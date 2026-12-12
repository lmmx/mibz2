#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
inc=../../../docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=${1:?scratch};d=${2:?fixtures}
mkdir -p "$w"
flags=(-O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt -fopenmp)
for p in predict verify;do
  g++ "${flags[@]}" "$p.cpp" -o "$w/poles-$p"
  OMP_NUM_THREADS=${3:-3} "$w/poles-$p" "$d/blocks" |cmp - "${p:0:1}.csv"
done
python3 sum.py p.csv|diff -u p.txt -
python3 check.py|diff -u totals.txt -
g++ "${flags[@]}" -O1 -fsanitize=address,undefined -fno-omit-frame-pointer verify.cpp -o "$w/poles-safe"
OMP_NUM_THREADS=1 "$w/poles-safe" "$d/blocks" 5|cmp - <(head -31 v.csv)
