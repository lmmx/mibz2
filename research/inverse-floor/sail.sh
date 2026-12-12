#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -mpclmul -mavx2 -Wall -Wextra -Werror -pedantic sail.cpp -o "$d/sail"
"$d/sail" ../../corpora/wikidata.bz2 "$d/floor/pivot.bz2" sail-gaps.tsv >sail.tsv 2>sail.log
