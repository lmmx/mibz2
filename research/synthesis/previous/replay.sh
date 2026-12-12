#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
inc=../../../docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=${1:?scratch};d=${2:?fixtures}
mkdir -p "$w"
flags=(-O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt -fopenmp)
for p in probe count;do
  g++ "${flags[@]}" "$p.cpp" -o "$w/previous-$p"
  OMP_NUM_THREADS=${3:-3} "$w/previous-$p" "$d/blocks" |cmp - "$p.csv"
done
python3 summary.py probe.csv count.csv|diff -u totals.txt -
for p in probe count;do
  g++ "${flags[@]}" -O1 -fsanitize=address,undefined -fno-omit-frame-pointer "$p.cpp" -o "$w/previous-$p-safe"
  n=5
  if [ "$p" = probe ];then lines=71;else lines=36;fi
  OMP_NUM_THREADS=1 "$w/previous-$p-safe" "$d/blocks" "$n"|cmp - <(head -"$lines" "$p.csv")
done
