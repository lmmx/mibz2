#!/usr/bin/env bash
set -euo pipefail
inc=$(git rev-parse --show-toplevel)/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=${1:?scratch from couples}
data=${2:?fixtures}
for args in 'check checks' 'sign signs' 'close closed'
do
  read -r t f <<< "$args"
  python3 -B "$t.py" >"$w/$f.txt"
  cmp "$w/$f.txt" "$f.txt"
done
flags=(-std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt)
g++ -O1 -g -fsanitize=address,undefined -fno-omit-frame-pointer -no-pie "${flags[@]}" metrics.cpp -o "$w/rsm"
"$w/rsm" | diff small.txt -
"$w/rsm" "$data/blocks" "$w/g" 4 >"$w/rsm.csv"
g++ -O3 "${flags[@]}" metrics.cpp -o "$w/rm1"
"$w/rm1" "$data/blocks" "$w/g" >"$w/met.csv"
cmp metrics.csv "$w/met.csv"
python3 totals.py | diff totals.txt -
