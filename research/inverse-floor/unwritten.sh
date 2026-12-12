#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -mpclmul -mavx2 -Wall -Wextra -Werror -pedantic unwritten.cpp -o "$d/unwritten"
"$d/unwritten" ../../corpora/wikidata.bz2 "$d/floor/pivot.bz2" >unwritten.tsv 2>unwritten.log
