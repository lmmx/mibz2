#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -mpclmul -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic yielding.cpp -o "$d/yielding"
"$d/yielding" ../../corpora/wikidata.bz2 >"$d/yielding.tsv" 2>yielding.log
gzip -cn9 "$d/yielding.tsv" >yielding.tsv.gz
