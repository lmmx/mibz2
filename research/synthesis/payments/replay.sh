#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
base=$(git rev-parse --show-toplevel)
inc=$base/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$1
for id in tiny proof trial cert; do
    options=()
    if [ "$id" = tiny ] || [ "$id" = proof ]; then options=(-fsanitize=undefined -fno-sanitize-recover=all); fi
    g++ -std=c++17 -O3 -mavx2 -mbmi2 -mpopcnt -Wall -Wextra -Werror -I"$inc" "${options[@]}" "$id.cpp" -o "$w/pay-$id"
done
for id in tiny proof; do "$w/pay-$id" |diff "$id.txt" -;done
for id in trial cert; do "$w/pay-$id" "$w/blocks" >"$w/pay-$id.csv"; done
cmp actual.csv "$w/pay-trial.csv"
cmp cert.csv "$w/pay-cert.csv"
python3 report.py | diff report.txt -
python3 cert.py | diff cert.txt -
