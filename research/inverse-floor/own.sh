#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -mpclmul -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic own.cpp -o "$d/own"
"$d/own" ../../corpora/wikidata.bz2 "$d/floor/pivot.bz2" >"$d/own.tsv" 2>own.log
gzip -cn9 "$d/own.tsv" >own.tsv.gz
