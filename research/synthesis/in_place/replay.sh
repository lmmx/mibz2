#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
base=$(git rev-parse --show-toplevel)
inc=$base/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$1
mkdir -p "$w"
flags=(-O3 -Wall -Wextra -Werror -march=skylake -I"$inc" -std=c++17)
g++ "${flags[@]}" -fsanitize=address,undefined -fno-sanitize-recover=all check.cpp -o "$w/states"
"$w/states" | diff safe.txt -
g++ "${flags[@]}" coverage.cpp -o "$w/coverage"
"$w/coverage" "$2/blocks" > "$w/coverage.csv" 2>"$w/high.txt"
diff coverage.csv "$w/coverage.csv"
diff high.txt "$w/high.txt"
g++ "${flags[@]}" price.cpp -o "$w/apply"
"$w/apply" "$2/blocks" 0 >"$w/apply.txt"
grep '^table' price.csv|diff "$w/apply.txt" -
g++ "${flags[@]}" split.cpp -o "$w/pieces"
python3 report.py|diff report.txt -
