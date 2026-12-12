#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -mpclmul -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic growing.cpp -o "$d/growing"
"$d/growing" ../../corpora/wikidata.bz2 >"$d/growing.tsv" 2>growing.log
gzip -cn9 "$d/growing.tsv" >growing.tsv.gz
