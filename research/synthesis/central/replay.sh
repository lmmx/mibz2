#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?scratch}; d=${2:?fixtures}; cpu=${3:-2}
mkdir -p "$w"
inc=../../../docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
flags=(-O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt)
g++ "${flags[@]}" -fopenmp test.cpp -o "$w/central"
OMP_NUM_THREADS=3 "$w/central" "$d/blocks" |cmp - test.csv
python3 totals.py test.csv|diff -u shape.txt -
python3 show.py price.csv|diff -u screen.txt -
python3 compare.py impact.csv|diff -u effect.txt -
g++ "${flags[@]}" -fopenmp -O1 -fsanitize=address,undefined -fno-omit-frame-pointer test.cpp -o "$w/central-debug"
OMP_NUM_THREADS=2 "$w/central-debug" "$d/blocks" 6 |cmp - <(awk -F, 'NR==1||$1<6' test.csv)
flags+=(-march=skylake -fno-pie -no-pie)
rustc --edition 2021 -D warnings -C opt-level=3 -C target-cpu=skylake -C panic=abort --crate-type=staticlib check.rs -o "$w/libcrc.a"
g++ "${flags[@]}" price.cpp "$w/libcrc.a" -ldl -lpthread -lm -o "$w/clock"
taskset -c "$cpu" "$w/clock" "$d/blocks" 431 12 >"$w/price.csv"
python3 show.py "$w/price.csv"
g++ "${flags[@]}" impact.cpp -o "$w/explicit"
taskset -c "$cpu" "$w/explicit" "$d/blocks" >"$w/impact.csv"
python3 compare.py "$w/impact.csv"
