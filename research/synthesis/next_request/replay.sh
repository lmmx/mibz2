#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
inc=../../../docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=${1:?scratch};d=${2:?fixtures}
mkdir -p "$w"
flags=(-O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt -fopenmp)
for p in estimate verify donor;do
  g++ "${flags[@]}" "$p.cpp" -o "$w/requests-$p"
  case "$p" in estimate)file=order.csv;;verify)file=seek.csv;;donor)file=donor.csv;;esac
  OMP_NUM_THREADS=${3:-3} "$w/requests-$p" "$d/blocks"|cmp - "$file"
done
python3 counter.py|diff -u counter.txt -
python3 check.py|diff -u counts.txt -
g++ "${flags[@]}" -O1 -fsanitize=address,undefined -fno-omit-frame-pointer donor.cpp -o "$w/requests-safe"
OMP_NUM_THREADS=1 "$w/requests-safe" "$d/blocks" 5|cmp - <(head -6 donor.csv)
