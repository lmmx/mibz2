#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic late.cpp -o "$d/late"
"$d/late" ../../corpora/wikidata.bz2 "$d/floor/"{pivot.bz2,first.pack,next.pack} >late.tsv 2>late.log
