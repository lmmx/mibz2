#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?absolute scratch};data=${2:?absolute fixtures}
inc=../../../docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
mkdir -p "$w"
flags=(-std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt)
g++ -O3 "${flags[@]}" audit.cpp -o "$w/ticket-check"
"$w/ticket-check" "$data/blocks"|cmp - counts.csv
g++ -O3 "${flags[@]}" test.cpp -o "$w/ticket-apply"
"$w/ticket-apply" "$data/blocks"|cmp - edits.csv
python3 stats.py times.csv|diff -u stats.txt -
g++ -O1 -g -fsanitize=address,undefined -fno-sanitize-recover=all -fno-omit-frame-pointer -fno-pie -no-pie "${flags[@]}" test.cpp -o "$w/ticket-clean"
"$w/ticket-clean" "$data/blocks"|cmp - edits.csv
g++ -O3 "${flags[@]}" -march=skylake -fno-pie -no-pie timing.cpp -o "$w/ticket-time"
taskset -c "${3:-2}" "$w/ticket-time" "$data/blocks" > "$w/ticket-time.csv"
python3 stats.py "$w/ticket-time.csv"
