#!/bin/bash
set -eu
cd "$(dirname "$0")"
base=$(git rev-parse --show-toplevel)
inc=$base/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$1
g++ -std=c++17 -O3 -mavx2 -mbmi2 -mpopcnt -Wall -Wextra -Werror -I"$inc" check.cpp -o "$w/check-debt"
g++ -std=c++17 -O3 -mavx2 -mbmi2 -mpopcnt -Wall -Wextra -Werror -I"$inc" -fsanitize=undefined -fno-sanitize-recover=all tiny.cpp -o "$w/test-debt"
"$w/test-debt" | diff tiny.txt -
"$w/check-debt" "$w/blocks" >"$w/check-debt.csv"
cmp actual.csv "$w/check-debt.csv"
python3 report.py | diff report.txt -
