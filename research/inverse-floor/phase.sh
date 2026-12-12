#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -fopenmp -mavx2 -mbmi2 -mpopcnt phase.cpp -o "$d/phase"
"$d/phase" ../../corpora/wikidata.bz2 "$d/floor/phase.bin" "${1:-3}" >phase.tsv 2>phase.log
sha256sum "$d/floor/phase.bin" >>phase.log
