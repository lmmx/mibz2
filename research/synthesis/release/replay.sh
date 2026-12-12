#!/usr/bin/env bash
set -euo pipefail
inc=$(git rev-parse --show-toplevel)/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=${1:?scratch from couples}
data=${2:?fixtures}
flags=(-std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt)
g++ -O3 "${flags[@]}" screen.cpp -o "$w/exposure"
"$w/exposure" "$data/blocks" "$w/g" >"$w/exposure.csv"
python3 report.py "$w/exposure.csv" |diff summary.txt -
g++ -O1 -g -fsanitize=address,undefined -fno-omit-frame-pointer -no-pie "${flags[@]}" stream.cpp -o "$w/stream-tests"
"$w/stream-tests" | diff synthetic.txt -
"$w/stream-tests" "$data/blocks" "$w/g" 4 > "$w/small.csv"
g++ -O3 "${flags[@]}" stream.cpp -o "$w/stream"
"$w/stream" "$data/blocks" "$w/g" >"$w/stream.csv"
cmp "$w/stream.csv" streaming.csv
python3 count.py |diff checked.txt -
