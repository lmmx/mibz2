#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?prepared fixture directory}")
cd research/synthesis/reverse_crc
python3 -B big.py "$w"
g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt -mpclmul verify.cpp -o "$w/backcheck"
"$w/backcheck" 2>"$w/test.log"
"$w/backcheck" "$w"/large0? >"$w/six.csv"
"$w/backcheck" "$w/blocks" >"$w/outer.csv" 2>"$w/outer.log"
for x in test.log six.csv outer.csv outer.log;do cmp "$w/$x" "$x";done
