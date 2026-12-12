#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -mpclmul -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic entrant.cpp -o "$d/entrant"
"$d/entrant" ../../corpora/wikidata.bz2 >"$d/entrant.tsv" 2>entrant.log
gzip -cn9 "$d/entrant.tsv" >entrant.tsv.gz
