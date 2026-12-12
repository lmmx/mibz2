#!/usr/bin/env bash
set -euo pipefail
inc=$(git rev-parse --show-toplevel)/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=${1:?absolute scratch path}
data=${2:?fixtures}
mkdir -p "$w"
flags=(-std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt)
for t in check validate prewire
do
  g++ -O1 -g -fsanitize=address,undefined -fno-omit-frame-pointer -no-pie "${flags[@]}" "$t.cpp" -o "$w/tiny-$t"
  "$w/tiny-$t" >"$w/$t.txt"
  "$w/tiny-$t" "$data/blocks" "$w/g" 4 >"$w/$t-first.csv"
done
for args in 'price prices' 'check cost' 'capacity cap' 'validate actual' 'prewire forward'
do
   read -r t out <<< "$args"
   g++ -O3 "${flags[@]}" "$t.cpp" -o "$w/check-$t"
   "$w/check-$t" "$data/blocks" "$w/g" >"$w/$out.csv"
   cmp "$w/$out.csv" "$out.csv"
done
for args in 'quantify price' 'screen screen' 'cap cap' 'lines lines' 'fwd fwd'
do
    read -r t out <<< "$args"
    python3 "$t.py" >"$w/$out.txt"
    cmp "$w/$out.txt" "$out.txt"
done
