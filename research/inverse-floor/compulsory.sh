#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt compulsory.cpp -o "$d/compulsory"
"$d/compulsory" ../../corpora/wikidata.bz2 "$d/floor/"{saving,reorder}.bin >compulsory.tsv 2>compulsory.log
