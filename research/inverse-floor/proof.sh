#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -mpclmul -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic proof.cpp -o "$d/proof"
"$d/proof" ../../corpora/wikidata.bz2 "$d/floor/pivot.bz2" >proof.tsv 2>proof.log
