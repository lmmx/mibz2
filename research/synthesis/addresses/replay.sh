#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
inc=../../../docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=${1:?scratch};d=${2:?fixtures}
mkdir -p "$w"
flags=(-O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt -fopenmp)
for p in size verify;do
  if [ "$p" = size ];then out=s.csv;else out=actual.csv;fi
  g++ "${flags[@]}" "$p.cpp" -o "$w/address-$p"
  OMP_NUM_THREADS=${3:-3} "$w/address-$p" "$d/blocks" |cmp - "$out"
  g++ "${flags[@]}" -O1 -fsanitize=address,undefined -fno-omit-frame-pointer "$p.cpp" -o "$w/address-$p-safe"
  OMP_NUM_THREADS=1 "$w/address-$p-safe" "$d/blocks" 5|cmp - <(head -21 "$out")
done
python3 sum.py s.csv|diff -u totals.txt -
python3 check.py|diff -u a.txt -
