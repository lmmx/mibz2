#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
base=$(git rev-parse --show-toplevel)
inc=$base/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$1
sed '/^using Path=/,$d' ../diagonal/queue.cpp >"$w/tally-store.hpp"
for id in trial tiny queue; do
    options=()
    if [ "$id" = tiny ]; then options=(-fsanitize=undefined -fno-sanitize-recover=all); fi
    g++ -std=c++17 -O3 -mavx2 -mbmi2 -mpopcnt -Wall -Wextra -Werror -I"$inc" -I"$w" -I../diagonal "${options[@]}" "$id.cpp" -o "$w/tally-$id"
done
"$w/tally-tiny" | diff tiny.txt -
for id in trial queue; do "$w/tally-$id" "$w/blocks" >"$w/tally-$id.csv"; done
cmp actual.csv "$w/tally-trial.csv"
cmp queue.csv "$w/tally-queue.csv"
python3 report.py | diff report.txt -
python3 compare.py | diff compare.txt -
