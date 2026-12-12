#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt reserve.cpp -o "$d/reserve"
"$d/reserve" ../../corpora/wikidata.bz2 "$d/floor/"{saving,reorder}.bin >reserve.tsv 2>reserve.log
