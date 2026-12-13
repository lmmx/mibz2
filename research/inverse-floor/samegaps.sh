#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic samegaps.cpp -o "$d/samegaps"
"$d/samegaps" ../../corpora/wikidata.bz2 "$d/floor/probegrid.tsv" "$d/gapdebt.tsv" >samegaps.tsv 2>samegaps.log
gzip -cn9 "$d/gapdebt.tsv" >gapdebt.tsv.gz
