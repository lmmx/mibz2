#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
w=$1
bash ../line_dates/fixture.sh "$w" "$2"
flags=(-O3 -std=c++20 -Wall -Wextra -Werror -pedantic -mpclmul -mavx2 -mbmi2 -I"$w/research/inverse-floor")
g++ "${flags[@]}" cost.cpp -o "$w/lanes"
"$w/lanes" "$w/marked.txt"|cmp - cost.csv
g++ "${flags[@]}" -O1 -fsanitize=address,undefined -fno-omit-frame-pointer -fno-sanitize-recover=all tiny.cpp -o "$w/lane-small"
"$w/lane-small"|diff -u tiny.txt -
g++ "${flags[@]}" check.cpp -o "$w/lanes-check"
"$w/lanes-check" "$2/wiki.bz2"|cmp - actual.csv
python3 summary.py|diff -u totals.txt -
