#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
w=$1
mkdir -p "$w"
inc=../../../docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
flags=(-std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt -fopenmp)
for k in 32 4 256 16 64;do
  g++ "${flags[@]}" -O3 -DCELL="$k" verify.cpp -o "$w/last$k"
  if [[ "$k" = 32 ]];then
    OMP_NUM_THREADS=${3:-3} "$w/last$k" "$2/blocks" > "$w/actual.csv"
  else
    OMP_NUM_THREADS=${3:-3} "$w/last$k" "$2/blocks" 431 J > "$w/cell$k.csv"
  fi
done
g++ "${flags[@]}" -O1 -fsanitize=address,undefined -fno-omit-frame-pointer -fno-sanitize-recover=all verify.cpp -o "$w/last-safe"
OMP_NUM_THREADS=1 "$w/last-safe" "$2/blocks" 5 |cmp - <(head -21 "$w/actual.csv")
python3 total.py "$w/actual.csv" "$w/cell"{4,16,64,256}.csv > "$w/totals.txt"
