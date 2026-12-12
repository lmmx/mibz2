#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
flags=(-std=c++20 -O3 -mbmi2 -mpopcnt -Wall -Wextra -pedantic)
g++ "${flags[@]}" single_test.cpp -o "$d/single-test"
"$d/single-test" >single_test.log
g++ "${flags[@]}" single.cpp -o "$d/single"
"$d/single" ../../corpora/wikidata.bz2 "$d/floor/pivot.bz2" "${1:-7}" >single.tsv 2>single.log
