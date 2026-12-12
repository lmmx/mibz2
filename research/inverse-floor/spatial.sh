#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -mpclmul -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic spatial.cpp -o "$d/spatial"
"$d/spatial" ../../corpora/wikidata.bz2 >spatial.tsv 2>spatial.log
