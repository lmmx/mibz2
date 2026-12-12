#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
flags=(-std=c++20 -O3 -mpclmul -mssse3 -msse4.1 -Wall -Wextra -pedantic)
g++ "${flags[@]}" ragged_test.cpp -o "$d/ragged-test"
"$d/ragged-test" >ragged_test.log
g++ "${flags[@]}" ragged.cpp -o "$d/ragged"
"$d/ragged" ../../corpora/wikidata.bz2 "$d/floor/pivot.bz2" "${1:-9}" >ragged.tsv 2>ragged.log
