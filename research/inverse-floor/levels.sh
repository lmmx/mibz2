#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -mpclmul -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic levels.cpp -o "$d/levels"
"$d/levels" ../../corpora/wikidata.bz2 levelheight.tsv >levels.tsv 2> levels.log
