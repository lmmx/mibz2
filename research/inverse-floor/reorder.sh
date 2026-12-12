#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt reorder.cpp -o "$d/reorder"
"$d/reorder" ../../corpora/wikidata.bz2 "$d/floor/"{saving,reorder}.bin >reorder.tsv 2>reorder.log
sha256sum "$d/floor/reorder.bin" >>reorder.log
