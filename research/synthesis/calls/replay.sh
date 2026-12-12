#!/bin/bash
set -eu
cd "$(dirname "$0")"
base=$(git rev-parse --show-toplevel)
inc=$base/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$1
g++ -std=c++17 -O3 -mavx2 -mbmi2 -mpopcnt -Wall -Wextra -Werror -I"$inc" trial.cpp -o "$w/forward-calls"
g++ -std=c++17 -O3 -mavx2 -mbmi2 -mpopcnt -Wall -Wextra -Werror -I"$inc" -fsanitize=undefined -fno-sanitize-recover=all tiny.cpp -o "$w/calls-tiny"
"$w/calls-tiny" | diff tiny.txt -
"$w/forward-calls" "$w/blocks" >"$w/forward-calls.csv"
cmp actual.csv "$w/forward-calls.csv"
python3 report.py | diff report.txt -
