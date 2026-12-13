#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
bash run.sh "$@"
for f in actual.csv cell{4,16,64,256}.csv totals.txt;do cmp "$f" "$1/$f";done
inc=../../../docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
g++ -std=c++17 -O3 -Wall -Wextra -Werror -I"$inc" -mavx2 -mbmi2 -mpopcnt first.cpp -o "$1/first"
"$1/first" |diff first.txt -
