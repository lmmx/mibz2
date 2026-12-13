#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -mavx2 -mpclmul -mbmi2 -Wall -Wextra -Werror -pedantic inventory.cpp -o "$d/inventory"
"$d/inventory" ../../corpora/wikidata.bz2 >inventory.tsv 2>inventory.log
