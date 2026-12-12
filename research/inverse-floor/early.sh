#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt early.cpp -o "$d/early"
"$d/early" ../../corpora/wikidata.bz2 "$d/floor/"{saving,reorder,early}.bin >early.tsv 2>early.log
