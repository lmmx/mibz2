#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?absolute scratch}
d=${2:?absolute data}
bash build.sh "$w" verify synthetic
if test "$#" -gt 2; then alt="$3"; else
    p="$w/research/inverse-floor"
    g++ -std=c++20 -O3 -Wall -Wextra -pedantic "$p/pivot.cpp" -o "$w/pivot"
    alt="$w/other.bz2"
    "$w/pivot" "$d/wiki.bz2" "$p/ports.tsv" "$p/guided.tsv" "$alt" "$w/circuits.tsv" > "$w/pivot.tsv"
fi
test "$(sha256sum "$alt"|cut -d ' ' -f1)" = 5563e3a2a76e15132cb5f3568d2119f086cd121eb4001f2c3afd19741ab4c0a4
"$w/synthetic" >"$w/synthetic.txt"
cmp synthetic.txt "$w/synthetic.txt"
"$w/verify" "$d/wiki.bz2" "$alt" > "$w/runs.csv" 2>"$w/checks.txt"
cmp checks.txt "$w/checks.txt"
cmp runs.csv "$w/runs.csv"
python3 reduce.py "$w/runs.csv" >"$w/result.txt"
cmp result.txt "$w/result.txt"
