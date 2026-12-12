#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -mpclmul -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic joined.cpp -o "$d/joined"
"$d/joined" ../../corpora/wikidata.bz2 "$d/floor/"{pivot.bz2,joined.bin} >joined.tsv 2>joined.log
sha256sum "$d/floor/joined.bin" >>joined.log
