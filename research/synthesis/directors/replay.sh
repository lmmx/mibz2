#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
base=$(git rev-parse --show-toplevel)
inc=$base/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$1
flags=(-O3 -Wall -Wextra -Werror -mbmi -mbmi2 -mavx2 -mlzcnt -mpopcnt -I"$inc" -std=c++17)
g++ "${flags[@]}" -fsanitize=address,undefined -fno-sanitize-recover=all tiny.cpp -o "$w/di-tiny"
"$w/di-tiny" | diff tiny.txt -
g++ "${flags[@]}" check.cpp -o "$w/di-check"
"$w/di-check" "$w/blocks" 0 > "$w/di-stats"
grep '^table' price.csv |diff "$w/di-stats" -
g++ "${flags[@]}" coding.cpp -o "$w/di-coding"
"$w/di-coding" "$w/blocks" |diff coding.txt -
python3 report.py |diff report.txt -
