#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
inc=../../../docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=${1:?absolute scratch}; d=${2:?absolute fixtures}
mkdir -p "$w"
export OMP_NUM_THREADS=${3:-3}
flags=(-O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt -fopenmp)
for c in see probe canonical;do
 g++ "${flags[@]}" "$c.cpp" -o "$w/untied-$c"
 case "$c" in probe)ref=all.csv;; see)ref=see.txt;; canonical)ref=canonical.csv;;esac
 "$w/untied-$c" "$d/blocks"|cmp - "$ref"
done
python3 sum.py all.csv|diff -u summary.txt -
python3 compare.py canonical.csv|diff -u comparison.txt -
g++ "${flags[@]}" -O1 -fsanitize=address,undefined -fno-omit-frame-pointer probe.cpp -o "$w/untied-debug"
OMP_NUM_THREADS=1 "$w/untied-debug" "$d/blocks" 4 |cmp - <(awk -F, 'NR==1||$1<4' all.csv)
