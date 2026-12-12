#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?absolute scratch}
d=${2:?fixtures}
bash build.sh "$w"
p=$w/research/inverse-floor
g++ -std=c++20 -O3 -Wall -Wextra -pedantic "$p/pivot.cpp" -o "$w/pivot"
"$w/pivot" "$d/wiki.bz2" "$p/ports.tsv" "$p/guided.tsv" "$w/other.bz2" "$w/circuits.tsv" > "$w/pivot.tsv"
test "$(sha256sum "$w/other.bz2" | cut -d ' ' -f1)" = 5563e3a2a76e15132cb5f3568d2119f086cd121eb4001f2c3afd19741ab4c0a4
"$w/verify" "$d/wiki.bz2" "$w/other.bz2" > "$w/runs.csv" 2>"$w/checks.txt"
cmp checks.txt "$w/checks.txt"
cmp runs.csv "$w/runs.csv"
python3 reduce.py "$w/runs.csv" >"$w/result.txt"
cmp result.txt "$w/result.txt"
