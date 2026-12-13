#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic operationcount.cpp -o "$d/operationcount"
"$d/operationcount" ../../corpora/wikidata.bz2 "$d/floor/probegrid.tsv" >"$d/operationcount.tsv" 2>operationcount.log
gzip -cn9 "$d/operationcount.tsv" >operationcount.tsv.gz
